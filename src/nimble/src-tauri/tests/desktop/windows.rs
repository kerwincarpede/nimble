use std::{ffi::c_void, mem::size_of, time::Duration};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, RECT, WPARAM},
        Graphics::{
            Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
            Gdi::{
                BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, ClientToScreen,
                CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject,
                GetDC, GetDIBits, ReleaseDC, SRCCOPY, SelectObject,
            },
        },
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
            Input::KeyboardAndMouse::{
                INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
                KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
                MOUSEINPUT, MapVirtualKeyW, SendInput, VIRTUAL_KEY,
            },
            WindowsAndMessaging::{
                AllowSetForegroundWindow, FindWindowW, GetClientRect, GetForegroundWindow,
                GetSystemMetrics, GetWindowTextW, IsIconic, IsWindowVisible, PostMessageW,
                SM_CXSCREEN, SM_CYSCREEN, SetCursorPos, SetForegroundWindow, WM_CLOSE,
            },
        },
    },
    core::HSTRING,
};

use crate::session::{Frame, Image, wait_until};

pub struct System;

fn text(error: windows::core::Error) -> String {
    format!("Windows: {error}")
}

fn send(event: INPUT) -> Result<(), String> {
    if unsafe { SendInput(&[event], size_of::<INPUT>() as i32) } == 1 {
        Ok(())
    } else {
        Err(format!(
            "Windows refused simulated input. {}",
            windows::core::Error::from_thread()
        ))
    }
}

fn claim_last_input() -> Result<(), String> {
    send(INPUT {
        r#type: INPUT_MOUSE,
        ..INPUT::default()
    })
}

impl System {
    pub fn open() -> Result<Self, String> {
        let previous =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if previous.0.is_null() {
            return Err("Windows could not select per-monitor DPI coordinates.".into());
        }
        Ok(Self)
    }

    fn find(&self, title: &str) -> Option<HWND> {
        unsafe { FindWindowW(None, &HSTRING::from(title)) }.ok()
    }

    fn require(&self, title: &str) -> Result<HWND, String> {
        self.find(title)
            .ok_or_else(|| format!("No window is titled {title}."))
    }

    pub fn frame(&self, title: &str) -> Result<Option<Frame>, String> {
        let Some(window) = self
            .find(title)
            .filter(|window| unsafe { IsWindowVisible(*window) }.as_bool())
        else {
            return Ok(None);
        };
        let mut bounds = RECT::default();
        unsafe {
            DwmGetWindowAttribute(
                window,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&raw mut bounds).cast(),
                size_of::<RECT>() as u32,
            )
        }
        .map_err(text)?;
        Ok(Some(Frame {
            x: bounds.left,
            y: bounds.top,
            width: bounds.right - bounds.left,
            height: bounds.bottom - bounds.top,
        }))
    }

    pub fn minimised(&self, title: &str) -> Result<bool, String> {
        Ok(unsafe { IsIconic(self.require(title)?) }.as_bool())
    }

    pub fn shown(&self, title: &str) -> Result<bool, String> {
        Ok(self
            .find(title)
            .is_some_and(|window| unsafe { IsWindowVisible(window) }.as_bool()))
    }

    pub fn focused(&self) -> Result<String, String> {
        let mut title = [0u16; 512];
        let length = unsafe { GetWindowTextW(GetForegroundWindow(), &mut title) };
        Ok(String::from_utf16_lossy(&title[..length.max(0) as usize]))
    }

    pub fn focus(&self, title: &str) -> Result<(), String> {
        let window = self.require(title)?;
        wait_until(&format!("{title} has focus"), || {
            if unsafe { GetForegroundWindow() } == window {
                return Ok(true);
            }
            claim_last_input()?;
            let _ = unsafe { SetForegroundWindow(window) };
            Err(format!("{:?} has focus.", self.focused()?))
        })
    }

    pub fn allow_focus(&self, pid: u32) -> Result<(), String> {
        wait_until("Windows lets Nimble take focus", || {
            claim_last_input()?;
            unsafe { AllowSetForegroundWindow(pid) }
                .map(|()| true)
                .map_err(text)
        })
    }

    pub fn client_point(&self, title: &str, x: i32, y: i32) -> Result<(i32, i32), String> {
        let mut point = POINT { x, y };
        if !unsafe { ClientToScreen(self.require(title)?, &mut point) }.as_bool() {
            return Err("Windows could not locate the client point.".into());
        }
        Ok((point.x, point.y))
    }

    pub fn client_fraction(&self, title: &str, x: f64, y: f64) -> Result<(i32, i32), String> {
        let mut rect = RECT::default();
        unsafe { GetClientRect(self.require(title)?, &mut rect) }.map_err(text)?;
        self.client_point(
            title,
            (x * f64::from(rect.right)) as i32,
            (y * f64::from(rect.bottom)) as i32,
        )
    }

    pub fn click(&self, (x, y): (i32, i32)) -> Result<(), String> {
        unsafe { SetCursorPos(x, y) }.map_err(text)?;
        for flags in [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP] {
            send(INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dwFlags: flags,
                        ..MOUSEINPUT::default()
                    },
                },
            })?;
            std::thread::sleep(Duration::from_millis(30));
        }
        Ok(())
    }

    pub fn close_focused(&self) -> Result<(), String> {
        unsafe { PostMessageW(Some(GetForegroundWindow()), WM_CLOSE, WPARAM(0), LPARAM(0)) }
            .map_err(text)
    }

    pub fn tap(&self, key: &str) -> Result<(), String> {
        self.key(key, true)?;
        self.key(key, false)
    }

    pub fn key(&self, key: &str, down: bool) -> Result<(), String> {
        let key = VIRTUAL_KEY(match key {
            "F2" => 0x71,
            "F9" => 0x78,
            "F10" => 0x79,
            "Escape" => 0x1b,
            "Backspace" => 0x08,
            "Tab" => 0x09,
            "Alt" => 0xa4,
            "Control" => 0xa2,
            "Numpad1" => 0x61,
            letter if matches!(letter.as_bytes(), [b'A'..=b'Z']) => u16::from(letter.as_bytes()[0]),
            _ => return Err(format!("The desktop tests cannot press {key}.")),
        });
        let flags = if down {
            KEYBD_EVENT_FLAGS::default()
        } else {
            KEYEVENTF_KEYUP
        };
        send(keyboard(key, flags))?;
        std::thread::sleep(Duration::from_millis(30));
        Ok(())
    }

    pub fn capture(&self) -> Result<Image, String> {
        let (width, height) =
            unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        let mut pixels = vec![0u8; width.max(0) as usize * height.max(0) as usize * 4];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..BITMAPINFOHEADER::default()
            },
            ..BITMAPINFO::default()
        };
        let (copied, lines) = unsafe {
            let screen = GetDC(None);
            let memory = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, width, height);
            let previous = SelectObject(memory, bitmap.into());
            let copied = BitBlt(
                memory,
                0,
                0,
                width,
                height,
                Some(screen),
                0,
                0,
                SRCCOPY | CAPTUREBLT,
            );
            SelectObject(memory, previous);
            let lines = GetDIBits(
                memory,
                bitmap,
                0,
                height as u32,
                Some(pixels.as_mut_ptr().cast::<c_void>()),
                &raw mut info,
                DIB_RGB_COLORS,
            );
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(memory);
            ReleaseDC(None, screen);
            (copied, lines)
        };
        copied.map_err(text)?;
        if lines != height {
            return Err("Windows could not read the screen.".into());
        }
        let (pixels, _) = pixels.as_chunks::<4>();
        Ok(Image {
            width: width as u32,
            height: height as u32,
            scale: 1,
            rgb: pixels
                .iter()
                .flat_map(|[blue, green, red, _]| [*red, *green, *blue])
                .collect(),
        })
    }
}

fn keyboard(key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: unsafe { MapVirtualKeyW(u32::from(key.0), MAPVK_VK_TO_VSC) } as u16,
                dwFlags: flags,
                ..KEYBDINPUT::default()
            },
        },
    }
}
