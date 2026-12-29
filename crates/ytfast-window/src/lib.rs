//! A curtain over a new window: Windows keeps the window out of sight
//! ("cloaked") while it is placed, maximised and drawn the first time, so
//! what the user sees first is the finished picture.
//!
//! Without it a maximised window flashed as YTFast opened: winit maximises
//! a hidden window by showing it and hiding it again (emilk/egui#7746), and
//! eframe shows the window just before it hands over the first picture.
//! egui 0.37 cloaks its windows itself in the same way (emilk/egui#8687):
//! once the pinned fork is at that version, look whether this can go.
//!
//! Elsewhere than on Windows there is no curtain, and none is needed.

//!
//! And where another program's window is on a Mac ([`window_of`]), for the
//! guide that stands beside System Settings.

use raw_window_handle::HasWindowHandle;

/// Keeps a window out of sight until it is dropped.
#[derive(Debug)]
pub struct Curtain {
    #[cfg(windows)]
    window: std::num::NonZeroIsize,
}

impl Curtain {
    /// Draws the curtain over `window`; `None` where there is none to draw,
    /// or when Windows refuses (the window then opens as it always did).
    #[cfg(windows)]
    pub fn over(window: &impl HasWindowHandle) -> Option<Self> {
        let raw_window_handle::RawWindowHandle::Win32(handle) =
            window.window_handle().ok()?.as_raw()
        else {
            return None;
        };
        let window = handle.hwnd;
        cloak(window, true).then_some(Self { window })
    }

    /// Draws the curtain over `window`: there is none to draw here.
    #[cfg(not(windows))]
    pub fn over(_window: &impl HasWindowHandle) -> Option<Self> {
        None
    }
}

#[cfg(windows)]
impl Drop for Curtain {
    fn drop(&mut self) {
        cloak(self.window, false);
    }
}

/// Asks Windows to cloak `window` or show it again; whether it did. (A
/// window closed meanwhile is refused, which harms nothing.)
#[cfg(windows)]
#[expect(unsafe_code)]
fn cloak(window: std::num::NonZeroIsize, on: bool) -> bool {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
    let value = i32::from(on);
    // SAFETY: the attribute is a BOOL (4 bytes), read from `value` only
    // during the call; an invalid window is an error, not undefined.
    let result = unsafe {
        DwmSetWindowAttribute(
            window.get() as windows_sys::Win32::Foundation::HWND,
            DWMWA_CLOAK as u32,
            (&raw const value).cast(),
            size_of::<i32>() as u32,
        )
    };
    result >= 0
}

/// Where the frontmost window of `program` (its name, as the Mac shows it)
/// is on the screen: left, top, width and height in points. `None` when it
/// has none, and elsewhere than on a Mac. Asks for no permission: a window's
/// place and its program's name are open to all, its title and picture not.
#[cfg(target_os = "macos")]
#[expect(unsafe_code)]
pub fn window_of(program: &str) -> Option<[f32; 4]> {
    use objc2_core_foundation::{
        CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect,
    };
    use objc2_core_graphics::{
        CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
        kCGWindowBounds, kCGWindowLayer, kCGWindowOwnerName,
    };
    let windows = CGWindowListCopyWindowInfo(
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
        0,
    )?;
    // SAFETY: the system documents this array as one of dictionaries, each
    // with strings for keys; the values are checked as they are read.
    let windows: CFRetained<CFArray<CFDictionary<CFString, CFType>>> =
        unsafe { CFRetained::cast_unchecked(windows) };
    // SAFETY: constants of the system's, there as long as the program runs.
    let (owner, layer, bounds) = unsafe { (kCGWindowOwnerName, kCGWindowLayer, kCGWindowBounds) };
    windows.iter().find_map(|window| {
        let name = window.get(owner)?.downcast::<CFString>().ok()?;
        let layer = window.get(layer)?.downcast::<CFNumber>().ok()?;
        if name.to_string() != program || layer.as_i32() != Some(0) {
            return None;
        }
        let bounds = window.get(bounds)?.downcast::<CFDictionary>().ok()?;
        let mut rect = CGRect::default();
        // SAFETY: `rect` is written during the call only, and a dictionary
        // that holds no rectangle is refused.
        let read = unsafe { CGRectMakeWithDictionaryRepresentation(Some(&bounds), &mut rect) };
        let place = [
            rect.origin.x as f32,
            rect.origin.y as f32,
            rect.size.width as f32,
            rect.size.height as f32,
        ];
        (read && is_a_window(place)).then_some(place)
    })
}

/// Whether `place` is large enough for a window somebody works in. A program
/// has strips and shades of its own too (Chrome in full screen, a bar 41 high
/// above the screen), and one of them may come first.
#[cfg(target_os = "macos")]
fn is_a_window([_, _, width, height]: [f32; 4]) -> bool {
    width >= 300.0 && height >= 200.0
}

/// Only a Mac is asked.
#[cfg(not(target_os = "macos"))]
pub fn window_of(_program: &str) -> Option<[f32; 4]> {
    None
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    /// The menu bar's program has no window of the usual kind, and a name
    /// nobody has none at all; asking harms nothing.
    #[test]
    fn a_program_without_a_window_has_no_place() {
        assert_eq!(super::window_of("no program has this name"), None);
    }

    #[test]
    fn a_strip_is_not_the_window() {
        assert!(!super::is_a_window([0.0, -73.0, 1728.0, 41.0]));
        assert!(super::is_a_window([120.0, 80.0, 715.0, 620.0]));
    }
}
