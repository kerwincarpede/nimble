use tao::{platform::windows::WindowExtWindows, window::Window};
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{IsIconic, SW_HIDE, ShowWindow},
};

fn handle(window: &Window) -> HWND {
    HWND(window.hwnd() as *mut _)
}

pub fn minimised(window: &Window) -> bool {
    unsafe { IsIconic(handle(window)) }.as_bool()
}

pub fn hide(window: &Window) {
    let _ = unsafe { ShowWindow(handle(window), SW_HIDE) };
}
