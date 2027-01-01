use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use tauri::AppHandle;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{CopyEnhMetaFileW, DeleteEnhMetaFile, HENHMETAFILE};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardOwner,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::{
    CF_BITMAP, CF_DSPBITMAP, CF_DSPENHMETAFILE, CF_DSPMETAFILEPICT, CF_ENHMETAFILE, CF_GDIOBJFIRST,
    CF_GDIOBJLAST, CF_METAFILEPICT, CF_OWNERDISPLAY, CF_PALETTE, CF_UNICODETEXT,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_LEFT, VK_LWIN,
    VK_MENU, VK_RWIN, VK_SHIFT, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetForegroundWindow,
    GetWindowThreadProcessId, HWND_MESSAGE, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx,
    PM_NOREMOVE, PM_QS_SENDMESSAGE, PM_REMOVE, PeekMessageW, QS_ALLINPUT, QS_SENDMESSAGE,
    RegisterClassW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_DESTROYCLIPBOARD, WM_RENDERALLFORMATS,
    WM_RENDERFORMAT, WNDCLASSW,
};
use windows::core::{PCWSTR, w};

use super::{Front, Outcome, Start, System, another_snippet_waits, run};
use crate::leader::input::{Hold, REPLAY_TAG, a_paste_waits, hold_typing};
use crate::snippets::text::Prepared;

const CLASS: PCWSTR = w!("NimbleSnippetClipboard");
const TEXT: u32 = CF_UNICODETEXT.0 as u32;
const METAFILE: u32 = CF_ENHMETAFILE.0 as u32;
const OPEN_LIMIT: Duration = Duration::from_millis(300);
const OPEN_PAUSE: Duration = Duration::from_millis(10);
const BUSY: &str = "Another app is using the clipboard. Try again.";

thread_local! {
    static OFFERED: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
    static READS: Cell<usize> = const { Cell::new(0) };
    static OFFERING: Cell<bool> = const { Cell::new(false) };
    static OWNED: Cell<bool> = const { Cell::new(false) };
}

enum Saved {
    Bytes(u32, Vec<u8>),
    Metafile(HENHMETAFILE),
}

fn gave_up(message: impl FnOnce() -> String) {
    if cfg!(feature = "desktop-tests") {
        eprintln!("Snippet clipboard: {}", message());
    }
}

fn last_error() -> String {
    windows::core::Error::from_thread().to_string()
}

fn answer_apps_reading_the_clipboard(limit: Duration) {
    let limit = u32::try_from(limit.as_millis()).unwrap_or(u32::MAX);
    let mut message = MSG::default();
    unsafe {
        MsgWaitForMultipleObjectsEx(None, limit, QS_SENDMESSAGE, MWMO_INPUTAVAILABLE);
        let _ = PeekMessageW(
            &raw mut message,
            None,
            0,
            0,
            PM_NOREMOVE | PM_QS_SENDMESSAGE,
        );
    }
}

struct Opened;

impl Opened {
    fn by(window: HWND) -> Option<Self> {
        let until = Instant::now() + OPEN_LIMIT;
        loop {
            if unsafe { OpenClipboard(Some(window)) }.is_ok() {
                return Some(Self);
            }
            if Instant::now() >= until {
                break;
            }
            answer_apps_reading_the_clipboard(OPEN_PAUSE);
        }
        gave_up(|| format!("it stayed open elsewhere: {}", last_error()));
        None
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

fn memory(bytes: &[u8]) -> Option<HGLOBAL> {
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)).ok()?;
        let into = GlobalLock(memory);
        if into.is_null() {
            let _ = GlobalFree(Some(memory));
            return None;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), into.cast(), bytes.len());
        let _ = GlobalUnlock(memory);
        Some(memory)
    }
}

fn put(format: u32, bytes: &[u8]) -> bool {
    let Some(memory) = memory(bytes) else {
        gave_up(|| format!("no memory for format {format}: {}", last_error()));
        return false;
    };
    let given = unsafe { SetClipboardData(format, Some(HANDLE(memory.0))) };
    if let Err(error) = &given {
        gave_up(|| format!("format {format} wasn't taken: {error}"));
        let _ = unsafe { GlobalFree(Some(memory)) };
    }
    given.is_ok()
}

fn put_text() -> bool {
    let bytes: Vec<u8> = OFFERED.with_borrow(|text| {
        text.iter()
            .chain(&[0])
            .flat_map(|unit| unit.to_ne_bytes())
            .collect()
    });
    put(TEXT, &bytes)
}

fn is_memory(format: u32) -> bool {
    let others = [
        CF_BITMAP,
        CF_METAFILEPICT,
        CF_PALETTE,
        CF_ENHMETAFILE,
        CF_OWNERDISPLAY,
        CF_DSPBITMAP,
        CF_DSPMETAFILEPICT,
        CF_DSPENHMETAFILE,
    ];
    let gdi = u32::from(CF_GDIOBJFIRST.0)..=u32::from(CF_GDIOBJLAST.0);
    !others.iter().any(|other| u32::from(other.0) == format) && !gdi.contains(&format)
}

fn bytes_of(memory: HGLOBAL) -> Option<Vec<u8>> {
    unsafe {
        let from = GlobalLock(memory);
        if from.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(from.cast::<u8>(), GlobalSize(memory)).to_vec();
        let _ = GlobalUnlock(memory);
        Some(bytes)
    }
}

fn text_of(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|unit| u16::from_ne_bytes(*unit))
        .take_while(|unit| *unit != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

fn saved() -> Vec<Saved> {
    let mut saved = Vec::new();
    let mut format = 0;
    loop {
        format = unsafe { EnumClipboardFormats(format) };
        if format == 0 {
            return saved;
        }
        if !is_memory(format) && format != METAFILE {
            continue;
        }
        let data = match unsafe { GetClipboardData(format) } {
            Ok(data) => data,
            Err(error) => {
                gave_up(|| format!("format {format} couldn't be saved: {error}"));
                continue;
            }
        };
        if format == METAFILE {
            let copy = unsafe { CopyEnhMetaFileW(HENHMETAFILE(data.0), PCWSTR::null()) };
            if copy.is_invalid() {
                gave_up(|| "a metafile couldn't be saved".into());
            } else {
                saved.push(Saved::Metafile(copy));
            }
            continue;
        }
        match bytes_of(HGLOBAL(data.0)) {
            Some(bytes) => saved.push(Saved::Bytes(format, bytes)),
            None => gave_up(|| format!("format {format} couldn't be read: {}", last_error())),
        }
    }
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    first: WPARAM,
    second: LPARAM,
) -> LRESULT {
    match message {
        WM_RENDERFORMAT => {
            if first.0 == TEXT as usize && put_text() {
                READS.set(READS.get() + 1);
            }
            LRESULT(0)
        }
        WM_RENDERALLFORMATS => {
            if OFFERING.get()
                && let Some(_opened) = Opened::by(window)
                && owner() == Some(window)
            {
                put_text();
            }
            LRESULT(0)
        }
        WM_DESTROYCLIPBOARD => {
            if OFFERING.get() {
                gave_up(|| "another app replaced the snippet".into());
            }
            OWNED.set(false);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(window, message, first, second) },
    }
}

fn owner() -> Option<HWND> {
    unsafe { GetClipboardOwner() }.ok()
}

fn key(key: VIRTUAL_KEY, down: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS::default();
    if key == VK_LEFT {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: REPLAY_TAG,
            },
        },
    }
}

fn send(inputs: &[INPUT]) -> Result<(), String> {
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) } as usize;
    if sent == inputs.len() {
        Ok(())
    } else {
        Err("Windows blocked the keys.".into())
    }
}

pub(super) fn front() -> Front {
    let window = unsafe { GetForegroundWindow() };
    if window.is_invalid() {
        return Front::Unknown;
    }
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
    if process == std::process::id() {
        Front::Nimble
    } else {
        Front::App(window.0 as u64)
    }
}

struct Clipboard {
    app: AppHandle,
    window: HWND,
    saved: Vec<Saved>,
}

impl Clipboard {
    fn new(app: AppHandle) -> Result<Self, String> {
        let window = unsafe {
            let module = GetModuleHandleW(None).map_err(|error| error.to_string())?;
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: module.into(),
                lpszClassName: CLASS,
                ..WNDCLASSW::default()
            });
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                PCWSTR::null(),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(module.into()),
                None,
            )
        }
        .map_err(|error| error.to_string())?;
        Ok(Self {
            app,
            window,
            saved: Vec::new(),
        })
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        for saved in self.saved.drain(..) {
            if let Saved::Metafile(copy) = saved {
                let _ = unsafe { DeleteEnhMetaFile(Some(copy)) };
            }
        }
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

impl System for Clipboard {
    fn front(&mut self) -> Front {
        front()
    }

    fn clipboard_text(&mut self) -> Result<String, String> {
        let _opened = Opened::by(self.window).ok_or(BUSY)?;
        if unsafe { IsClipboardFormatAvailable(TEXT) }.is_err() {
            return Ok(String::new());
        }
        unsafe { GetClipboardData(TEXT) }
            .ok()
            .and_then(|data| bytes_of(HGLOBAL(data.0)))
            .map(|bytes| text_of(&bytes))
            .ok_or_else(|| BUSY.into())
    }

    fn offer(&mut self, text: &str) -> Result<(), String> {
        OFFERED.set(text.replace('\n', "\r\n").encode_utf16().collect());
        let _opened = Opened::by(self.window).ok_or(BUSY)?;
        self.saved = saved();
        unsafe { EmptyClipboard() }.map_err(|error| error.to_string())?;
        OWNED.set(true);
        OFFERING.set(true);
        gave_up(|| format!("saved {} formats", self.saved.len()));
        for (name, value) in [
            (w!("ExcludeClipboardContentFromMonitorProcessing"), 0_u32),
            (w!("CanIncludeInClipboardHistory"), 0),
            (w!("CanUploadToCloudClipboard"), 0),
        ] {
            let format = unsafe { RegisterClipboardFormatW(name) };
            if format != 0 {
                put(format, &value.to_ne_bytes());
            }
        }
        let _ = unsafe { SetClipboardData(TEXT, None) };
        Ok(())
    }

    fn pump(&mut self, time: Duration) {
        let until = Instant::now() + time;
        loop {
            let mut message = MSG::default();
            while unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&raw const message) };
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            unsafe {
                MsgWaitForMultipleObjectsEx(
                    None,
                    u32::try_from(left.as_millis()).unwrap_or(u32::MAX).max(1),
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                )
            };
        }
    }

    fn modifiers_down(&mut self) -> bool {
        [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
            .iter()
            .any(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0)
    }

    fn send_paste(&mut self) -> Result<(), String> {
        send(&[
            key(VK_CONTROL, true),
            key(VK_V, true),
            key(VK_V, false),
            key(VK_CONTROL, false),
        ])
    }

    fn reads(&self) -> usize {
        READS.get()
    }

    fn send_left(&mut self, count: usize) -> Result<(), String> {
        let presses: Vec<INPUT> = (0..count)
            .flat_map(|_| [key(VK_LEFT, true), key(VK_LEFT, false)])
            .collect();
        send(&presses)
    }

    fn hold_typing(&mut self, hold: Hold) -> bool {
        hold_typing(&self.app, hold)
    }

    fn a_paste_waits(&self) -> bool {
        a_paste_waits(&self.app) || another_snippet_waits()
    }

    fn owns(&mut self) -> bool {
        let now = owner();
        let ours = OWNED.get() && now == Some(self.window);
        if !ours {
            gave_up(|| {
                format!(
                    "not ours any more: told so {}, owner {now:?}, window {:?}",
                    !OWNED.get(),
                    self.window
                )
            });
        }
        ours
    }

    fn restore(&mut self) {
        let Some(_opened) = Opened::by(self.window) else {
            return self.keep();
        };
        if !self.owns() {
            return;
        }
        OFFERING.set(false);
        if let Err(error) = unsafe { EmptyClipboard() } {
            OFFERING.set(true);
            gave_up(|| format!("it couldn't be emptied: {error}"));
            return;
        }
        for saved in self.saved.drain(..) {
            match saved {
                Saved::Bytes(format, bytes) => {
                    put(format, &bytes);
                }
                Saved::Metafile(copy) => {
                    if let Err(error) = unsafe { SetClipboardData(METAFILE, Some(HANDLE(copy.0))) }
                    {
                        gave_up(|| format!("the metafile wasn't taken: {error}"));
                        let _ = unsafe { DeleteEnhMetaFile(Some(copy)) };
                    }
                }
            }
        }
    }

    fn keep(&mut self) {
        if let Some(_opened) = Opened::by(self.window)
            && self.owns()
            && put_text()
        {
            OFFERING.set(false);
        }
    }
}

pub(super) fn paste(app: &AppHandle, snippet: Prepared, start: Start) -> Result<Outcome, String> {
    let app = app.clone();
    std::thread::spawn(move || {
        READS.set(0);
        OWNED.set(false);
        OFFERING.set(false);
        run(&mut Clipboard::new(app)?, &snippet, true, start)
    })
    .join()
    .unwrap_or_else(|_| Err("Nimble couldn't use the clipboard.".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_text_ends_at_its_first_nul() {
        let bytes: Vec<u8> = "Zoë 👋\0rest"
            .encode_utf16()
            .flat_map(u16::to_ne_bytes)
            .collect();
        assert_eq!(text_of(&bytes), "Zoë 👋");
        assert_eq!(text_of(&[0, 0, 7]), "");
    }
}
