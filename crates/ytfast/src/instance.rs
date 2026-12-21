//! One YTFast at a time (fastframe-instance, as Spotifast's): a second
//! launch (the Start menu, a shortcut, the program opened again) hands its
//! request to the YTFast running, which shows its window, and ends. Running
//! on with its window closed, YTFast would otherwise open a second copy,
//! playing over the first. The demo has a slot of its own, so it runs beside
//! the real app.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The slot's name: YTFast's bundle id, as on a Mac.
const APP_ID: &str = "io.github.likheet.ytfast";

/// What a launch asks the YTFast running.
pub mod request {
    /// Show the window (an ordinary launch).
    pub const SHOW: &str = "show";
    /// Nothing: a launch at sign-in finds YTFast already running.
    pub const START: &str = "start";
    /// Quit (`--quit`, for scripts such as `tools/look/demo.ps1`).
    pub const QUIT: &str = "quit";
    /// Press the button named after it (`--press`, for the demo opened out
    /// of the way: `driver.rs`).
    pub const PRESS: &str = "press ";
    /// Save a picture of the window in the file named after it (`--shot`,
    /// the demo out of the way).
    pub const SHOT: &str = "shot ";
    /// Write the window's named parts and their places in the file named
    /// after it (`--names`, the demo out of the way).
    pub const NAMES: &str = "names ";
    /// Move or press the demo's made-up pointer, as the words after it say
    /// (`--pointer`, the demo out of the way: `driver.rs`).
    pub const POINTER: &str = "pointer ";
    /// Take a film of the demo's window, as the words after it say
    /// (`--film`, the demo out of the way: `driver.rs`).
    pub const FILM: &str = "film ";
}

/// The most presses kept until the app takes them: a script sends one at
/// a time.
const MOST_PRESSES: usize = 32;

/// What other launches asked for, until the app takes it in.
#[derive(Default)]
pub struct Asked {
    show: AtomicBool,
    quit: AtomicBool,
    presses: Mutex<Vec<String>>,
    /// What else was asked of the demo's driver (`shot ...`, `names ...`
    /// and `pointer ...`), as asked.
    driver: Mutex<Vec<String>>,
}

impl Asked {
    /// A launch asked for the window since the last look.
    pub fn take_show(&self) -> bool {
        self.show.swap(false, Ordering::Relaxed)
    }

    /// A launch asked YTFast to quit since the last look.
    pub fn take_quit(&self) -> bool {
        self.quit.swap(false, Ordering::Relaxed)
    }

    /// The buttons launches asked to have pressed since the last look, by
    /// name, in order.
    pub fn take_presses(&self) -> Vec<String> {
        self.presses
            .lock()
            .map(|mut presses| std::mem::take(&mut *presses))
            .unwrap_or_default()
    }

    /// The pictures, lists of names and steps of the made-up pointer
    /// launches asked for since the last look, each as its request (`shot
    /// <file>`, `names <file>`, `pointer <what>`), in order.
    pub fn take_driver(&self) -> Vec<String> {
        self.driver
            .lock()
            .map(|mut asked| std::mem::take(&mut *asked))
            .unwrap_or_default()
    }

    /// Takes in one request; the answer goes back to the launch.
    pub fn handle(&self, request: &str, wake: &dyn Fn()) -> Option<String> {
        match request {
            request::SHOW => self.show.store(true, Ordering::Relaxed),
            request::QUIT => self.quit.store(true, Ordering::Relaxed),
            request::START => {}
            press if press.starts_with(request::PRESS) => {
                let mut presses = self.presses.lock().ok()?;
                if presses.len() >= MOST_PRESSES {
                    return None;
                }
                presses.push(press[request::PRESS.len()..].to_owned());
            }
            other
                if [
                    request::SHOT,
                    request::NAMES,
                    request::POINTER,
                    request::FILM,
                ]
                .iter()
                .any(|kind| other.starts_with(kind)) =>
            {
                let mut asked = self.driver.lock().ok()?;
                if asked.len() >= MOST_PRESSES {
                    return None;
                }
                asked.push(other.to_owned());
            }
            _ => return None,
        }
        wake();
        Some("ok".to_string())
    }
}

/// The real app's slot, or the demo's beside it.
fn slot(demo: bool) -> fastframe_instance::Slot {
    let slot = fastframe_instance::Slot::new(APP_ID);
    if demo && reference_demo() {
        slot.scoped("reference-demo")
    } else if demo {
        slot.scoped("demo")
    } else {
        slot
    }
}

/// A side-by-side design preview must not send commands to another demo.
pub fn reference_demo() -> bool {
    std::env::var_os("YTFAST_REFERENCE_DEMO").is_some()
}

/// Becomes the YTFast running (keep the guard while it runs), or hands
/// `request` to the one running and returns `None`: this launch then ends.
pub fn claim(
    demo: bool,
    request: &str,
    asked: &Arc<Asked>,
    waker: &fastframe_shell::Waker,
) -> Option<fastframe_instance::Guard> {
    let (asked, waker) = (Arc::clone(asked), waker.clone());
    match slot(demo).claim(request, move |request| {
        asked.handle(request, &|| waker.wake())
    }) {
        fastframe_instance::Claim::First(guard) => Some(guard),
        // The YTFast running took it, or did not answer (it may be
        // starting): either way this launch is not wanted.
        fastframe_instance::Claim::Running(_)
        | fastframe_instance::Claim::Declined
        | fastframe_instance::Claim::Unanswered => None,
    }
}

/// Whether a launch can reach the YTFast running: sends it the request
/// that asks for nothing, as a launch at sign-in does. Called by the
/// YTFast running itself, once it has its slot and its log: twice on the
/// owner's laptop a YTFast held its slot while the slot's file named a
/// port nobody listened on, so `--quit` and a second launch did nothing,
/// and the log (started only after the slot is claimed) said nothing of
/// it.
pub fn reachable(demo: bool) -> std::io::Result<()> {
    slot(demo).send(request::START).map(drop)
}

/// Asks the YTFast running (the demo, with `demo`) to quit; nothing when
/// none runs.
pub fn quit_running(demo: bool) {
    let _ = slot(demo).send(request::QUIT);
}

/// Asks the demo running to press its button named `name` (`driver.rs`);
/// nothing when none runs.
pub fn press_in_demo(name: &str) {
    if !name.contains('\n') {
        let _ = slot(true).send(&format!("{}{name}", request::PRESS));
    }
}

/// Asks the demo running's driver (`driver.rs`) for a picture of its window
/// (`request::SHOT`) or the list of its named parts (`request::NAMES`),
/// saved in the file `what` names, or for a step of its made-up pointer
/// (`request::POINTER`); nothing when none runs.
pub fn ask_demo(kind: &str, what: &str) {
    if !what.contains('\n') {
        let _ = slot(true).send(&format!("{kind}{what}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_are_kept_until_taken() {
        let asked = Asked::default();
        let woken = std::cell::Cell::new(0);
        let wake = || woken.set(woken.get() + 1);
        assert_eq!(asked.handle(request::SHOW, &wake).as_deref(), Some("ok"));
        assert_eq!(asked.handle(request::START, &wake).as_deref(), Some("ok"));
        assert_eq!(asked.handle("open-link x", &wake), None, "declined");
        assert_eq!(woken.get(), 2);
        // Presses are kept in order until taken, once, and at most 32.
        assert_eq!(asked.handle("press Home", &wake).as_deref(), Some("ok"));
        assert_eq!(asked.handle("press Next#2", &wake).as_deref(), Some("ok"));
        assert_eq!(asked.take_presses(), ["Home", "Next#2"]);
        assert!(asked.take_presses().is_empty());
        for _ in 0..MOST_PRESSES {
            assert!(asked.handle("press Home", &wake).is_some());
        }
        assert_eq!(asked.handle("press Home", &wake), None, "full");
        // A picture, a list of names and the made-up pointer's steps, as
        // asked, in order, once.
        assert!(asked.handle("pointer over Neon Harbour", &wake).is_some());
        assert!(asked.handle("shot C:/pictures/home.png", &wake).is_some());
        assert!(asked.handle("names C:/pictures/home.txt", &wake).is_some());
        assert!(asked.handle("pointer menu", &wake).is_some());
        assert_eq!(
            asked.take_driver(),
            [
                "pointer over Neon Harbour",
                "shot C:/pictures/home.png",
                "names C:/pictures/home.txt",
                "pointer menu"
            ]
        );
        assert!(asked.take_driver().is_empty());
        assert_eq!(asked.handle("pointer", &wake), None, "no words after it");
        assert!(asked.take_show());
        assert!(!asked.take_show(), "taken once");
        assert!(!asked.take_quit());
        asked.handle(request::QUIT, &wake);
        assert!(asked.take_quit());
    }
}
