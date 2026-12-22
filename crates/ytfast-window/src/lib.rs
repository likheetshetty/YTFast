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
