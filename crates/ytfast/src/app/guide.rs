//! The guide: a small window of its own that shows what to press while
//! YTFast's window is covered, by the Mac's own questions or by the browser
//! (its drawing: views/guide.rs). It comes for what has to be allowed, stands
//! beside the window it explains, and goes by itself.
//!
//! The way of it (a card docked beside System Settings that watches for the
//! permission) is that of the permission guides of other Mac apps
//! (PermissionGuide, PermissionFlow); no code of theirs is here.

use super::*;

/// What the guide shows how to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Answer the Mac's password box for this browser's sign-in.
    Password(Browser),
    /// Give YTFast Full Disk Access, in System Settings.
    FullDisk,
    /// Sign in to YouTube Music, in this browser.
    Browser(Browser),
}

pub struct Guide {
    pub step: Step,
    pub since: Instant,
    /// How long it waits before it shows.
    after: Duration,
    /// Since when what it asked for is done.
    pub done: Option<Instant>,
    /// The window it stands beside, where that is known.
    pub window: Option<egui::Rect>,
    looked: Option<Instant>,
}

/// A password box that comes does so about a second after the reading began.
/// A browser used before was allowed then ("Always Allow"), and a guide that
/// came and went for nothing at each sign-in would only startle.
const BOX_COMES: Duration = Duration::from_millis(1500);
const BOX_COMES_AGAIN: Duration = Duration::from_secs(4);
/// How often the permission, and where the settings' window is, are looked
/// at (both cost next to nothing).
const LOOK: Duration = Duration::from_millis(400);
/// How long the guide says that it is done before it goes.
const SAYS_DONE: Duration = Duration::from_millis(1600);

/// How wide the guide is, and its place from the screen's edges and from the
/// window it stands beside.
pub const WIDTH: f32 = 340.0;
const EDGE: f32 = 24.0;
const TOP: f32 = 48.0;
const GAP: f32 = 14.0;

impl Guide {
    fn new(step: Step, after: Duration) -> Self {
        Self {
            step,
            since: Instant::now(),
            after,
            done: None,
            window: None,
            looked: None,
        }
    }

    pub fn shows(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= self.after
    }
}

/// Where a guide of `size` stands on a `screen`: right of `window`, else left
/// of it, else under it; with no such window, or no room beside it, in the
/// screen's top right corner.
pub fn beside(window: Option<egui::Rect>, screen: egui::Vec2, size: egui::Vec2) -> egui::Pos2 {
    let corner = egui::pos2((screen.x - size.x - EDGE).max(0.0), TOP);
    let Some(window) = window else {
        return corner;
    };
    let top = window.top().min(screen.y - size.y - EDGE).max(0.0);
    if window.right() + GAP + size.x <= screen.x {
        egui::pos2(window.right() + GAP, top)
    } else if window.left() - GAP - size.x >= 0.0 {
        egui::pos2(window.left() - GAP - size.x, top)
    } else if window.bottom() + GAP + size.y <= screen.y {
        egui::pos2(window.center().x - size.x / 2.0, window.bottom() + GAP)
    } else {
        corner
    }
}

impl App {
    pub(super) fn guide_to(&mut self, step: Step) {
        self.guide = Some(Guide::new(step, Duration::ZERO));
    }

    /// The backend says what signing in is doing: while the browser's
    /// sign-in is read, a Mac may ask for a password.
    pub(super) fn guide_through(&mut self, progress: &str) {
        let Auth::Working { browser, .. } = self.auth else {
            return;
        };
        if self.machine.only_firefox
            || browser.safe_storage().is_none()
            || progress != crate::backend::reading(browser)
        {
            self.guide = None;
            return;
        }
        let used_before = self.settings.browser.as_deref() == Some(browser.label());
        let after = if used_before {
            BOX_COMES_AGAIN
        } else {
            BOX_COMES
        };
        self.guide = Some(Guide::new(Step::Password(browser), after));
    }

    /// Whether `browser`'s sign-in can only fail for now: Safari's, on a Mac
    /// that has not given YTFast Full Disk Access.
    pub fn needs_full_disk(&self, browser: Browser) -> bool {
        browser == Browser::Safari
            && !self.machine.only_firefox
            && (self.full_disk)() == Some(false)
    }

    /// Looks after the guide showing: finds the window it stands beside, and
    /// for Full Disk Access watches until it is given, then signs in.
    pub(super) fn tend_guide(&mut self, now: Instant) {
        let Some(guide) = &mut self.guide else {
            return;
        };
        if let Some(done) = guide.done {
            if now.saturating_duration_since(done) >= SAYS_DONE {
                self.guide = None;
                self.apply(Action::SignIn);
            }
            return;
        }
        if guide.step != Step::FullDisk
            || guide
                .looked
                .is_some_and(|at| now.saturating_duration_since(at) < LOOK)
        {
            return;
        }
        guide.looked = Some(now);
        if !self.demo && !cfg!(test) {
            guide.window = ytfast_window::window_of("System Settings")
                .map(|[x, y, w, h]| egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h)));
        }
        if (self.full_disk)() == Some(true) {
            guide.done = Some(now);
        }
    }
}
