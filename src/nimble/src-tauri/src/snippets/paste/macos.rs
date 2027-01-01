use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use core_foundation::string::CFString;
use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation, EventField, KeyCode};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use objc2::rc::Retained;
use objc2::runtime::{NSObject, ProtocolObject};
use objc2::{AnyThread, DefinedClass, define_class, msg_send};
use objc2_app_kit::{
    NSPasteboard, NSPasteboardContentsOptions, NSPasteboardItem, NSPasteboardItemDataProvider,
    NSPasteboardTypeString, NSPasteboardWriting, NSWorkspace,
};
use objc2_foundation::{NSArray, NSData, NSObjectProtocol, NSString};
use tauri::{AppHandle, Manager};

use super::destination::{Destination, runs_vim};
use super::{Front, Start, System, another_snippet_waits};
use crate::leader::OVERLAY;
use crate::leader::input::{Hold, REPLAY_TAG, a_paste_waits, hold_typing};

const TRANSIENT: &str = "org.nspasteboard.TransientType";
const COMBINED_SESSION: i32 = 0;
const LETTER_V: u16 = 9;
const LEFT_AT_ONCE: usize = 16;
const LEFT_PAUSE: Duration = Duration::from_millis(8);
const MENU_LIMIT: Duration = Duration::from_secs(1);
const MENU_EVERY: Duration = Duration::from_millis(5);
const KEYS_ANSWER: f32 = 0.05;
const MENU_GONE_FOR: Duration = Duration::from_millis(100);
const UNAVAILABLE: &str = "Nimble couldn't use the clipboard. Try again.";

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceFlagsState(state: i32) -> u64;
}

struct Provided {
    text: String,
    reads: Arc<AtomicUsize>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "NimbleSnippetProvider"]
    #[ivars = Provided]
    struct Provider;

    unsafe impl NSObjectProtocol for Provider {}

    unsafe impl NSPasteboardItemDataProvider for Provider {
        #[unsafe(method(pasteboard:item:provideDataForType:))]
        fn provide(&self, _: Option<&NSPasteboard>, item: &NSPasteboardItem, kind: &NSString) {
            item.setString_forType(&NSString::from_str(&self.ivars().text), kind);
            self.ivars().reads.fetch_add(1, Ordering::SeqCst);
        }
    }
);

impl Provider {
    fn new(provided: Provided) -> Retained<Self> {
        let this = Self::alloc().set_ivars(provided);
        unsafe { msg_send![super(this), init] }
    }
}

type Item = Vec<(String, Vec<u8>)>;

pub(super) struct Mac {
    app: AppHandle,
    start: Start,
    menu_gone_since: Option<Instant>,
    reads: Arc<AtomicUsize>,
    saved: Option<Vec<Item>>,
    text: String,
    ours: isize,
}

fn save(board: &NSPasteboard) -> Option<Vec<Item>> {
    let Some(items) = board.pasteboardItems() else {
        return Some(Vec::new());
    };
    let held = items.len();
    let saved: Vec<Item> = items
        .iter()
        .map(|item| {
            item.types()
                .iter()
                .filter_map(|kind| Some((kind.to_string(), item.dataForType(&kind)?.to_vec())))
                .collect::<Item>()
        })
        .filter(|item| !item.is_empty())
        .collect();
    (saved.len() == held).then_some(saved)
}

fn write(board: &NSPasteboard, items: &[Retained<NSPasteboardItem>]) -> bool {
    let objects: Vec<&ProtocolObject<dyn NSPasteboardWriting>> = items
        .iter()
        .map(|item| ProtocolObject::from_ref(&**item))
        .collect();
    board.writeObjects(&NSArray::from_slice(&objects))
}

fn mark(item: &NSPasteboardItem) {
    item.setString_forType(&NSString::new(), &NSString::from_str(TRANSIENT));
}

fn paste_key() -> u16 {
    crate::runtime::key_layout::macos::paste_key().unwrap_or(LETTER_V)
}

fn key_events(keys: &[(u16, bool, CGEventFlags)]) -> Result<Vec<CGEvent>, String> {
    let source = CGEventSource::new(CGEventSourceStateID::Private).map_err(|()| UNAVAILABLE)?;
    keys.iter()
        .map(|(key, down, flags)| {
            let event = CGEvent::new_keyboard_event(source.clone(), *key, *down)
                .map_err(|()| UNAVAILABLE.to_owned())?;
            event.set_flags(*flags);
            event.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, REPLAY_TAG);
            Ok(event)
        })
        .collect()
}

fn press(at: CGEventTapLocation, keys: &[(u16, bool, CGEventFlags)]) -> Result<(), String> {
    for event in key_events(keys)? {
        event.post(at);
    }
    Ok(())
}

const fn command_and(key: u16) -> [(u16, bool, CGEventFlags); 4] {
    let command = CGEventFlags::CGEventFlagCommand;
    [
        (KeyCode::COMMAND, true, command),
        (key, true, command),
        (key, false, command),
        (KeyCode::COMMAND, false, CGEventFlags::CGEventFlagNull),
    ]
}

impl Mac {
    pub(super) fn new(app: &AppHandle, start: Start) -> Self {
        Self {
            app: app.clone(),
            start,
            menu_gone_since: None,
            reads: Arc::default(),
            saved: None,
            text: String::new(),
            ours: 0,
        }
    }

    fn menu_has_keys(&mut self) -> bool {
        let has_keys = self
            .app
            .get_webview_window(OVERLAY)
            .is_some_and(|menu| menu.is_focused().unwrap_or(false));
        if has_keys {
            self.menu_gone_since = None;
        } else {
            self.menu_gone_since.get_or_insert_with(Instant::now);
        }
        has_keys
    }

    fn on_main<T: Send + 'static>(&self, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
        on_main(&self.app, work)
    }
}

fn on_main<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (send, receive) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = send.send(work());
    })
    .ok()?;
    receive.recv().ok()
}

fn app_with_the_keys() -> Option<u32> {
    let system = crate::macos_ax::system_wide_element()?;
    crate::macos_ax::set_messaging_timeout(&system, KEYS_ANSWER);
    let name = CFString::from_static_string("AXFocusedApplication");
    let (_, app) = crate::macos_ax::copy_attribute(&system, &name);
    let process = crate::macos_ax::element_pid(&app?).ok()?;
    u32::try_from(process).ok()
}

pub(super) fn menu_seen_with_keys() -> bool {
    app_with_the_keys() == Some(std::process::id())
}

fn app_has_its_keys_back(
    start: Start,
    menu_gone_for: Duration,
    with_the_keys: impl FnOnce() -> Option<u32>,
) -> bool {
    menu_gone_for >= MENU_GONE_FOR
        || start.menu_seen_with_keys
            && matches!((start.front, with_the_keys()), (Front::App(app), Some(now)) if app == u64::from(now))
}

fn destination() -> Destination {
    let Some(app) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
        return Destination::default();
    };
    let process = app.processIdentifier();
    let element = crate::macos_ax::application_element(process);
    if let Some(element) = &element {
        crate::macos_ax::set_messaging_timeout(element, KEYS_ANSWER);
    }
    let text_of = |part: &'static str, name: &'static str| {
        let attribute = CFString::from_static_string;
        let (_, part) = crate::macos_ax::copy_attribute(element.as_ref()?, &attribute(part));
        let (_, text) = crate::macos_ax::copy_attribute(&part?, &attribute(name));
        text?.downcast::<CFString>().map(|text| text.to_string())
    };
    Destination {
        names: [app.localizedName(), app.bundleIdentifier()]
            .into_iter()
            .flatten()
            .map(|name| name.to_string())
            .collect(),
        title: text_of("AXFocusedWindow", "AXTitle").unwrap_or_default(),
        role: text_of("AXFocusedUIElement", "AXRole"),
        process,
    }
}

pub(super) fn front(app: &AppHandle) -> Front {
    let process = on_main(app, || {
        NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .map(|app| app.processIdentifier())
    })
    .flatten()
    .and_then(|process| u32::try_from(process).ok());
    match process {
        Some(process) if process == std::process::id() => Front::Nimble,
        Some(process) => Front::App(process.into()),
        None => Front::Unknown,
    }
}

impl System for Mac {
    fn front(&mut self) -> Front {
        front(&self.app)
    }

    fn clipboard_text(&mut self) -> Result<String, String> {
        self.on_main(|| {
            NSPasteboard::generalPasteboard()
                .stringForType(unsafe { NSPasteboardTypeString })
                .map_or_else(String::new, |text| text.to_string())
        })
        .ok_or_else(|| UNAVAILABLE.into())
    }

    fn offer(&mut self, text: &str) -> Result<(), String> {
        self.menu_has_keys();
        self.text = text.to_owned();
        let provided = Provided {
            text: text.to_owned(),
            reads: self.reads.clone(),
        };
        let (saved, ours) = self
            .on_main(move || {
                let board = NSPasteboard::generalPasteboard();
                let saved = save(&board);
                board
                    .prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
                let item = NSPasteboardItem::new();
                let provider = Provider::new(provided);
                let kinds = NSArray::from_slice(&[unsafe { NSPasteboardTypeString }]);
                item.setDataProvider_forTypes(ProtocolObject::from_ref(&*provider), &kinds);
                mark(&item);
                (write(&board, &[item])).then(|| (saved, board.changeCount()))
            })
            .flatten()
            .ok_or(UNAVAILABLE)?;
        self.saved = saved;
        self.ours = ours;
        Ok(())
    }

    fn pump(&mut self, time: Duration) {
        std::thread::sleep(time);
    }

    fn modifiers_down(&mut self) -> bool {
        self.menu_has_keys();
        let held = CGEventFlags::CGEventFlagShift
            | CGEventFlags::CGEventFlagControl
            | CGEventFlags::CGEventFlagAlternate
            | CGEventFlags::CGEventFlagCommand;
        let down = unsafe { CGEventSourceFlagsState(COMBINED_SESSION) };
        down & held.bits() != 0
    }

    fn prepare(&mut self) -> Result<(), String> {
        if !self.menu_has_keys() && !self.start.menu_was_open {
            return Ok(());
        }
        let until = Instant::now() + MENU_LIMIT;
        loop {
            self.menu_has_keys();
            if let Some(gone_for) = self.menu_gone_since.map(|since| since.elapsed())
                && app_has_its_keys_back(self.start, gone_for, app_with_the_keys)
            {
                if cfg!(feature = "desktop-tests") {
                    eprintln!(
                        "Snippet paste: the app has the keys {} ms after the menu, seen with them: {}",
                        gone_for.as_millis(),
                        self.start.menu_seen_with_keys
                    );
                }
                return Ok(());
            }
            if Instant::now() >= until {
                return Err("The leader menu kept the keyboard.".into());
            }
            std::thread::sleep(MENU_EVERY);
        }
    }

    fn send_paste(&mut self) -> Result<(), String> {
        if !crate::macos_ax::process_trusted() {
            return Err("Nimble needs Accessibility to paste.".into());
        }
        let key = self.on_main(paste_key).unwrap_or(LETTER_V);
        press(CGEventTapLocation::HID, &command_and(key))
    }

    fn left_leaves_the_text(&mut self, over_lines: bool) -> bool {
        self.on_main(destination)
            .is_some_and(|there| there.left_leaves_the_text(over_lines, runs_vim))
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    fn send_left(&mut self, count: usize) -> Result<(), String> {
        let flags = CGEventFlags::CGEventFlagNumericPad | CGEventFlags::CGEventFlagSecondaryFn;
        for sent in 1..=count {
            press(
                CGEventTapLocation::Session,
                &[
                    (KeyCode::LEFT_ARROW, true, flags),
                    (KeyCode::LEFT_ARROW, false, flags),
                ],
            )?;
            if sent % LEFT_AT_ONCE == 0 {
                std::thread::sleep(LEFT_PAUSE);
            }
        }
        Ok(())
    }

    fn hold_typing(&mut self, hold: Hold) -> bool {
        hold_typing(&self.app, hold)
    }

    fn a_paste_waits(&self) -> bool {
        a_paste_waits(&self.app) || another_snippet_waits()
    }

    fn owns(&mut self) -> bool {
        let ours = self.ours;
        self.on_main(move || NSPasteboard::generalPasteboard().changeCount() == ours)
            .unwrap_or(false)
    }

    fn restore(&mut self) {
        let Some(saved) = self.saved.take() else {
            return self.keep();
        };
        let ours = self.ours;
        self.on_main(move || {
            let board = NSPasteboard::generalPasteboard();
            if board.changeCount() != ours {
                return;
            }
            board.clearContents();
            let items: Vec<_> = saved
                .into_iter()
                .map(|formats| {
                    let item = NSPasteboardItem::new();
                    for (kind, bytes) in formats {
                        item.setData_forType(&NSData::from_vec(bytes), &NSString::from_str(&kind));
                    }
                    item
                })
                .collect();
            if !items.is_empty() {
                write(&board, &items);
            }
        });
    }

    fn keep(&mut self) {
        let (ours, text) = (self.ours, self.text.clone());
        self.on_main(move || {
            let board = NSPasteboard::generalPasteboard();
            if board.changeCount() != ours {
                return;
            }
            board.prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
            let item = NSPasteboardItem::new();
            item.setString_forType(&NSString::from_str(&text), unsafe {
                NSPasteboardTypeString
            });
            mark(&item);
            write(&board, &[item]);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paste_goes_early_only_to_an_app_seen_to_get_the_keys_back_from_the_menu() {
        let start = Start {
            front: Front::App(7),
            held: false,
            menu_was_open: true,
            menu_seen_with_keys: true,
        };
        let early = Duration::from_millis(5);
        assert!(app_has_its_keys_back(start, early, || Some(7)));
        assert!(!app_has_its_keys_back(start, early, || Some(8)));
        assert!(!app_has_its_keys_back(start, early, || None));
        for unsure in [
            Start {
                menu_seen_with_keys: false,
                ..start
            },
            Start {
                front: Front::Unknown,
                ..start
            },
        ] {
            assert!(!app_has_its_keys_back(unsure, early, || Some(7)));
            assert!(app_has_its_keys_back(unsure, MENU_GONE_FOR, || None));
        }
    }

    #[test]
    fn pasting_lets_go_of_command_last() {
        let [first, .., last] = command_and(LETTER_V);
        assert_eq!((first.0, first.1), (KeyCode::COMMAND, true));
        assert_eq!((last.0, last.1), (KeyCode::COMMAND, false));
        assert!(last.2.is_empty());
    }
}
