use tao::{platform::windows::WindowExtWindows, window::Window};
use windows::{
    Win32::{
        Foundation::HWND,
        UI::{
            Input::KeyboardAndMouse::EnableWindow,
            WindowsAndMessaging::{
                CreateWindowExW, WS_CAPTION, WS_EX_DLGMODALFRAME, WS_POPUP, WS_VISIBLE,
            },
        },
    },
    core::w,
};

const SIZE: (i32, i32) = (240, 160);

pub fn open(owner: &Window, (x, y): (i32, i32)) {
    let owner = HWND(owner.hwnd() as *mut _);
    unsafe {
        CreateWindowExW(
            WS_EX_DLGMODALFRAME,
            w!("#32770"),
            w!("Test dialog"),
            WS_POPUP | WS_CAPTION | WS_VISIBLE,
            x - SIZE.0 / 2,
            y - SIZE.1 / 2,
            SIZE.0,
            SIZE.1,
            Some(owner),
            None,
            None,
            None,
        )
    }
    .expect("a test dialog");
    let _ = unsafe { EnableWindow(owner, false) };
}
