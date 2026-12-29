use std::collections::HashMap;

use tao::window::{Window, WindowId};

#[cfg(target_os = "linux")]
use gtk::prelude::*;
#[cfg(target_os = "linux")]
use tao::platform::unix::WindowExtUnix;

#[cfg(target_os = "windows")]
use tao::platform::windows::WindowExtWindows;
#[cfg(target_os = "windows")]
use windows::{
    Win32::{
        Foundation::HWND,
        UI::{
            Input::KeyboardAndMouse::GetFocus,
            WindowsAndMessaging::{
                CreateWindowExW, ES_AUTOHSCROLL, GetWindowTextW, WINDOW_EX_STYLE, WINDOW_STYLE,
                WS_BORDER, WS_CHILD, WS_VISIBLE,
            },
        },
    },
    core::w,
};

#[cfg(target_os = "linux")]
type Field = gtk::Entry;
#[cfg(target_os = "windows")]
type Field = HWND;

#[derive(Default)]
pub struct TextFields(HashMap<WindowId, Field>);

impl TextFields {
    pub fn new<'a>(windows: impl Iterator<Item = &'a Window>) -> Self {
        let mut fields = Self::default();
        for window in windows {
            fields.add(window);
        }
        fields
    }

    pub fn add(&mut self, window: &Window) {
        let field = new_field(window);
        self.0.insert(window.id(), field);
    }

    #[cfg(target_os = "linux")]
    pub fn focus(&self, window: &Window) {
        if let Some(field) = self.0.get(&window.id()) {
            field.grab_focus();
        }
    }

    pub fn report(&self, window: &Window) {
        if let Some(field) = self.0.get(&window.id()) {
            let (text, focused) = read_field(field);
            println!(
                "field {}",
                serde_json::json!({ "text": text, "focused": focused })
            );
        }
    }
}

#[cfg(target_os = "linux")]
pub fn copy(text: &str) {
    gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).set_text(text);
}

#[cfg(target_os = "linux")]
pub fn report_clipboard() {
    gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).request_text(|_, text| {
        println!("clipboard {}", serde_json::json!(text));
    });
}

#[cfg(target_os = "linux")]
fn new_field(window: &Window) -> Field {
    let entry = gtk::Entry::new();
    entry.set_widget_name("desktop-test-input");
    entry.set_margin_start(12);
    entry.set_margin_end(12);
    entry.set_margin_top(12);
    window
        .default_vbox()
        .unwrap()
        .pack_start(&entry, false, false, 0);
    entry.show();
    entry
}

#[cfg(target_os = "linux")]
fn read_field(field: &Field) -> (String, bool) {
    (field.text().to_string(), field.has_focus())
}

#[cfg(target_os = "windows")]
fn new_field(window: &Window) -> Field {
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("EDIT"),
            w!(""),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            12,
            12,
            320,
            26,
            Some(HWND(window.hwnd() as *mut _)),
            None,
            None,
            None,
        )
    }
    .expect("a test text field")
}

#[cfg(target_os = "windows")]
fn read_field(field: &Field) -> (String, bool) {
    let mut buffer = [0_u16; 256];
    let length = unsafe { GetWindowTextW(*field, &mut buffer) };
    (
        String::from_utf16_lossy(&buffer[..length.max(0) as usize]),
        unsafe { GetFocus() } == *field,
    )
}
