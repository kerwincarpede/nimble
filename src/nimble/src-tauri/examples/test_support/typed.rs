use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
use tao::event::KeyEvent;
use tao::keyboard::KeyCode;

#[derive(Default)]
pub struct Typed {
    text: Vec<char>,
    caret: usize,
}

impl Typed {
    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    pub fn press(&mut self, event: &KeyEvent, command: bool) {
        match event.physical_key {
            KeyCode::ArrowLeft => self.caret = self.caret.saturating_sub(1),
            KeyCode::KeyV if command => {
                let pasted = unsafe {
                    NSPasteboard::generalPasteboard().stringForType(NSPasteboardTypeString)
                };
                self.insert(&pasted.map(|text| text.to_string()).unwrap_or_default());
            }
            _ => self.insert(event.text.unwrap_or_default()),
        }
    }

    fn insert(&mut self, text: &str) {
        for character in text.chars() {
            self.text.insert(self.caret, character);
            self.caret += 1;
        }
    }
}
