#![cfg_attr(windows, windows_subsystem = "windows")]

use std::io::BufRead;

use tao::{
    dpi::{LogicalPosition, LogicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopWindowTarget},
    window::{Fullscreen, Window, WindowBuilder},
};

#[cfg(target_os = "windows")]
#[path = "test_support/dialog.rs"]
mod dialog;
#[cfg(any(target_os = "linux", target_os = "windows"))]
#[path = "test_support/text_fields.rs"]
mod text_fields;
#[cfg(target_os = "windows")]
#[path = "test_support/tray.rs"]
mod tray;

#[cfg(target_os = "macos")]
#[path = "test_support/typed.rs"]
mod typed;

#[cfg(any(target_os = "linux", target_os = "windows"))]
use text_fields::TextFields;

const WIDTH: f64 = 400.0;
const HEIGHT: f64 = 280.0;
const COLUMNS: usize = 2;
const SMALLEST_WIDTH: f64 = 320.0;
const SMALLEST_HEIGHT: f64 = 220.0;
const LARGEST_WIDTH: f64 = 460.0;
const LARGEST_HEIGHT: f64 = 330.0;
const ROOM_TO_GROW: LogicalPosition<f64> = LogicalPosition::new(300.0, 200.0);

enum Command {
    Open,
    #[cfg(target_os = "linux")]
    OpenUnfocused,
    OpenFixed {
        decorated: bool,
    },
    OpenLimited,
    #[cfg(target_os = "windows")]
    OpenDialog(usize, (i32, i32)),
    #[cfg(target_os = "windows")]
    Hide(usize),
    #[cfg(target_os = "windows")]
    HideWhenMinimised(usize),
    #[cfg(target_os = "linux")]
    OpenDialog(usize),
    Close(usize),
    Minimise(usize),
    Maximise(usize),
    Restore(usize),
    Reset(usize),
    Fullscreen(usize, bool),
    ReadField(usize),
    #[cfg(target_os = "linux")]
    FocusField(usize),
    #[cfg(target_os = "linux")]
    Copy(String),
    #[cfg(target_os = "linux")]
    ReadClipboard,
    Quit,
}

fn parse(line: &str) -> Option<Command> {
    let mut parts = line.split_whitespace();
    let verb = parts.next()?;
    let mut number = || {
        parts
            .next()
            .and_then(|value| value.parse::<usize>().ok())
            .and_then(|value| value.checked_sub(1))
    };
    match verb {
        "open" => Some(Command::Open),
        #[cfg(target_os = "linux")]
        "open-unfocused" => Some(Command::OpenUnfocused),
        "open-fixed" => Some(Command::OpenFixed { decorated: true }),
        "open-limited" => Some(Command::OpenLimited),
        "open-fixed-borderless" => Some(Command::OpenFixed { decorated: false }),
        #[cfg(target_os = "windows")]
        "open-dialog" => {
            let index = number()?;
            let x = parts.next()?.parse().ok()?;
            let y = parts.next()?.parse().ok()?;
            Some(Command::OpenDialog(index, (x, y)))
        }
        #[cfg(target_os = "windows")]
        "hide" => number().map(Command::Hide),
        #[cfg(target_os = "windows")]
        "hide-when-minimised" => number().map(Command::HideWhenMinimised),
        #[cfg(target_os = "linux")]
        "open-dialog" => number().map(Command::OpenDialog),
        "close" => number().map(Command::Close),
        "minimise" => number().map(Command::Minimise),
        "maximise" => number().map(Command::Maximise),
        "restore" => number().map(Command::Restore),
        "reset" => number().map(Command::Reset),
        "field" => number().map(Command::ReadField),
        #[cfg(target_os = "linux")]
        "focus-field" => number().map(Command::FocusField),
        #[cfg(target_os = "linux")]
        "copy" => Some(Command::Copy(parts.next()?.to_owned())),
        #[cfg(target_os = "linux")]
        "clipboard" => Some(Command::ReadClipboard),
        "fullscreen" => {
            let index = number()?;
            let on = match parts.next()? {
                "on" => true,
                "off" => false,
                _ => return None,
            };
            Some(Command::Fullscreen(index, on))
        }
        "quit" => Some(Command::Quit),
        _ => None,
    }
}

fn start_position(index: usize) -> LogicalPosition<f64> {
    let column = (index % COLUMNS) as f64;
    let row = (index / COLUMNS) as f64;
    LogicalPosition::new(40.0 + column * (WIDTH + 60.0), 40.0 + row * (HEIGHT + 60.0))
}

fn window_builder(prefix: &str, index: usize) -> WindowBuilder {
    WindowBuilder::new()
        .with_title(format!("{prefix} {}", index + 1))
        .with_inner_size(LogicalSize::new(WIDTH, HEIGHT))
        .with_position(start_position(index))
        .with_background_color((70, 110, 160, 255))
}

fn build_window(target: &EventLoopWindowTarget<Command>, prefix: &str, index: usize) -> Window {
    window_builder(prefix, index)
        .build(target)
        .expect("a test window")
}

fn build_fixed_window(
    target: &EventLoopWindowTarget<Command>,
    prefix: &str,
    index: usize,
    decorated: bool,
) -> Window {
    window_builder(prefix, index)
        .with_decorations(decorated)
        .with_resizable(false)
        .with_maximizable(false)
        .build(target)
        .expect("a test window")
}

fn build_limited_window(
    target: &EventLoopWindowTarget<Command>,
    prefix: &str,
    index: usize,
) -> Window {
    window_builder(prefix, index)
        .with_position(ROOM_TO_GROW)
        .with_min_inner_size(LogicalSize::new(SMALLEST_WIDTH, SMALLEST_HEIGHT))
        .with_max_inner_size(LogicalSize::new(LARGEST_WIDTH, LARGEST_HEIGHT))
        .build(target)
        .expect("a test window")
}

/// A window that asks the window manager not to focus it. It asks before it
/// is shown: tao's `with_focused(false)` takes the request back at the first
/// draw, which can be before the window manager reads it.
#[cfg(target_os = "linux")]
fn build_unfocused_window(
    target: &EventLoopWindowTarget<Command>,
    prefix: &str,
    index: usize,
) -> Window {
    use gtk::prelude::*;
    use tao::platform::unix::WindowExtUnix;

    let window = window_builder(prefix, index)
        .with_visible(false)
        .build(target)
        .expect("a test window");
    window.gtk_window().set_focus_on_map(false);
    window.gtk_window().show_all();
    window
}

#[cfg(target_os = "linux")]
fn build_dialog(
    target: &EventLoopWindowTarget<Command>,
    prefix: &str,
    index: usize,
    owner: &Window,
) -> Window {
    use gtk::prelude::*;
    use tao::platform::unix::{WindowBuilderExtUnix, WindowExtUnix};

    let window = window_builder(prefix, index)
        .with_transient_for(owner.gtk_window())
        .with_visible(false)
        .build(target)
        .expect("a test dialog");
    window.gtk_window().set_modal(true);
    window.gtk_window().show_all();
    window
}

fn main() {
    let count = match std::env::args().nth(1).map(|count| count.parse::<usize>()) {
        None => 1,
        Some(Ok(count)) if count > 0 => count,
        Some(_) => {
            eprintln!("Usage: test-windows [number of windows]");
            std::process::exit(2);
        }
    };
    let prefix = std::env::var("NIMBLE_TEST_WINDOW_PREFIX")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "Test window".into());
    let events = EventLoopBuilder::<Command>::with_user_event().build();
    let mut windows: Vec<Option<Window>> = (0..count)
        .map(|index| Some(build_window(&events, &prefix, index)))
        .collect();

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    let mut fields = TextFields::new(windows.iter().flatten());
    #[cfg(target_os = "macos")]
    let mut typed = std::collections::HashMap::<_, typed::Typed>::new();
    #[cfg(target_os = "macos")]
    let mut command_held = false;
    #[cfg(target_os = "windows")]
    let mut hides_when_minimised = std::collections::HashSet::new();

    let proxy = events.create_proxy();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            match parse(&line) {
                Some(command) => {
                    let _ = proxy.send_event(command);
                }
                None => eprintln!(
                    "Use open, open-unfocused (Linux), open-fixed, open-fixed-borderless, open-limited, open-dialog <n> (Linux), open-dialog <n> <x> <y> (Windows), hide <n> (Windows), hide-when-minimised <n> (Windows), close <n>, minimise <n>, maximise <n>, restore <n>, reset <n>, fullscreen <n> on|off or quit."
                ),
            }
        }
        // An app that Nimble launches has no input, so it stays open for a while.
        if let Some(seconds) = std::env::var("NIMBLE_TEST_WINDOW_SECONDS")
            .ok()
            .and_then(|seconds| seconds.parse().ok())
        {
            std::thread::sleep(std::time::Duration::from_secs(seconds));
        }
        let _ = proxy.send_event(Command::Quit);
    });

    events.run(move |event, target, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(Command::Open) => {
                let index = windows.len();
                let window = build_window(target, &prefix, index);
                #[cfg(any(target_os = "linux", target_os = "windows"))]
                fields.add(&window);
                windows.push(Some(window));
            }
            #[cfg(target_os = "linux")]
            Event::UserEvent(Command::OpenUnfocused) => {
                let index = windows.len();
                let window = build_unfocused_window(target, &prefix, index);
                fields.add(&window);
                windows.push(Some(window));
            }
            Event::UserEvent(Command::OpenFixed { decorated }) => {
                let index = windows.len();
                let window = build_fixed_window(target, &prefix, index, decorated);
                #[cfg(any(target_os = "linux", target_os = "windows"))]
                fields.add(&window);
                windows.push(Some(window));
            }
            Event::UserEvent(Command::OpenLimited) => {
                let index = windows.len();
                let window = build_limited_window(target, &prefix, index);
                #[cfg(any(target_os = "linux", target_os = "windows"))]
                fields.add(&window);
                windows.push(Some(window));
            }
            #[cfg(target_os = "windows")]
            Event::UserEvent(Command::OpenDialog(index, centre)) => {
                if let Some(Some(window)) = windows.get(index) {
                    dialog::open(window, centre);
                }
            }
            #[cfg(target_os = "windows")]
            Event::UserEvent(Command::Hide(index)) => {
                if let Some(Some(window)) = windows.get(index) {
                    tray::hide(window);
                }
            }
            #[cfg(target_os = "windows")]
            Event::UserEvent(Command::HideWhenMinimised(index)) => {
                if let Some(Some(window)) = windows.get(index) {
                    hides_when_minimised.insert(window.id());
                }
            }
            #[cfg(target_os = "windows")]
            Event::WindowEvent {
                window_id,
                event: WindowEvent::Resized(_),
                ..
            } if hides_when_minimised.contains(&window_id) => {
                if let Some(window) = windows
                    .iter()
                    .flatten()
                    .find(|window| window.id() == window_id)
                    && tray::minimised(window)
                {
                    tray::hide(window);
                }
            }
            #[cfg(target_os = "linux")]
            Event::UserEvent(Command::OpenDialog(owner)) => {
                if let Some(Some(window)) = windows.get(owner) {
                    let dialog = build_dialog(target, &prefix, windows.len(), window);
                    windows.push(Some(dialog));
                }
            }
            Event::UserEvent(Command::Close(index)) => {
                if let Some(slot) = windows.get_mut(index) {
                    slot.take();
                }
            }
            Event::UserEvent(Command::Minimise(index)) => {
                if let Some(Some(window)) = windows.get(index) {
                    window.set_minimized(true);
                }
            }
            Event::UserEvent(Command::Maximise(index)) => {
                if let Some(Some(window)) = windows.get(index) {
                    window.set_maximized(true);
                }
            }
            Event::UserEvent(Command::Restore(index)) => {
                if let Some(Some(window)) = windows.get(index) {
                    window.set_minimized(false);
                }
            }
            Event::UserEvent(Command::Reset(index)) => {
                if let Some(Some(window)) = windows.get(index) {
                    window.set_inner_size(LogicalSize::new(WIDTH, HEIGHT));
                    window.set_outer_position(start_position(index));
                }
            }
            Event::UserEvent(Command::Fullscreen(index, on)) => {
                if let Some(Some(window)) = windows.get(index) {
                    window.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
                }
            }
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            Event::UserEvent(Command::ReadField(index)) => {
                if let Some(Some(window)) = windows.get(index) {
                    fields.report(window);
                }
            }
            #[cfg(target_os = "linux")]
            Event::UserEvent(Command::FocusField(index)) => {
                if let Some(Some(window)) = windows.get(index) {
                    fields.focus(window);
                }
            }
            #[cfg(target_os = "linux")]
            Event::UserEvent(Command::Copy(text)) => text_fields::copy(&text),
            #[cfg(target_os = "linux")]
            Event::UserEvent(Command::ReadClipboard) => text_fields::report_clipboard(),
            #[cfg(target_os = "macos")]
            Event::UserEvent(Command::ReadField(index)) => {
                if let Some(Some(window)) = windows.get(index) {
                    let text = typed.get(&window.id()).map(typed::Typed::text);
                    println!("field {}", serde_json::json!({ "text": text }));
                }
            }
            #[cfg(target_os = "macos")]
            Event::WindowEvent {
                event: WindowEvent::ModifiersChanged(held),
                ..
            } => command_held = held.super_key(),
            #[cfg(target_os = "macos")]
            Event::WindowEvent {
                window_id,
                event: WindowEvent::KeyboardInput { event, .. },
                ..
            } => {
                if event.state == tao::event::ElementState::Pressed {
                    typed
                        .entry(window_id)
                        .or_default()
                        .press(&event, command_held);
                }
            }
            Event::UserEvent(Command::Quit) => *flow = ControlFlow::Exit,
            Event::WindowEvent {
                window_id,
                event: WindowEvent::CloseRequested,
                ..
            } => {
                for slot in &mut windows {
                    if slot.as_ref().is_some_and(|window| window.id() == window_id) {
                        slot.take();
                    }
                }
                if windows.iter().all(Option::is_none) {
                    *flow = ControlFlow::Exit;
                }
            }
            _ => {}
        }
    });
}
