//! The reads of a window's class and visible frame that the highlight,
//! tiling, Benches and the bar share on Windows.

use std::mem::size_of;

use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
    UI::WindowsAndMessaging::{GetClassNameW, GetWindowTextW, InternalGetWindowText},
};

/// A window's class name. Windows limits class names to 256 characters.
pub(crate) fn class_name(window: HWND) -> String {
    let mut name = [0u16; 256];
    let length = unsafe { GetClassNameW(window, &mut name) };
    String::from_utf16_lossy(&name[..usize::try_from(length).unwrap_or(0)])
}

/// The frame people see, without the invisible resize borders, or nothing
/// when the window has none, such as one that has just closed.
pub(crate) fn visible_bounds(window: HWND) -> Option<RECT> {
    let mut bounds = RECT::default();
    unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut bounds).cast(),
            size_of::<RECT>() as u32,
        )
    }
    .ok()?;
    Some(bounds)
}

/// A window's title, read with `GetWindowTextW` into the caller's buffer,
/// which sets the longest title the caller wants. This may send the window
/// a message.
pub(crate) fn title(window: HWND, buffer: &mut [u16]) -> String {
    let length = unsafe { GetWindowTextW(window, buffer) };
    String::from_utf16_lossy(&buffer[..usize::try_from(length).unwrap_or(0)])
}

/// A window's title as the window manager last saw it, which never waits
/// on a window that is not responding.
pub(crate) fn cached_title(window: HWND, buffer: &mut [u16]) -> String {
    let length = unsafe { InternalGetWindowText(window, buffer) };
    String::from_utf16_lossy(&buffer[..usize::try_from(length).unwrap_or(0)])
}
