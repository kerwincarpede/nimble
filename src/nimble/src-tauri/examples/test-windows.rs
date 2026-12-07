use std::io::BufRead;

use tao::{
    dpi::{LogicalPosition, LogicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};

const WIDTH: f64 = 400.0;
const HEIGHT: f64 = 280.0;
const COLUMNS: usize = 2;

enum Command {
    Minimise(usize),
    Restore(usize),
    Quit,
}

fn parse(line: &str) -> Option<Command> {
    let (verb, number) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
    let index = number.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
    match verb {
        "minimise" => index.map(Command::Minimise),
        "restore" => index.map(Command::Restore),
        "quit" => Some(Command::Quit),
        _ => None,
    }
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
    let events = EventLoopBuilder::<Command>::with_user_event().build();
    let windows: Vec<_> = (0..count)
        .map(|index| {
            let column = (index % COLUMNS) as f64;
            let row = (index / COLUMNS) as f64;
            WindowBuilder::new()
                .with_title(format!("Test window {}", index + 1))
                .with_inner_size(LogicalSize::new(WIDTH, HEIGHT))
                .with_position(LogicalPosition::new(
                    40.0 + column * (WIDTH + 60.0),
                    40.0 + row * (HEIGHT + 60.0),
                ))
                .with_background_color((70, 110, 160, 255))
                .build(&events)
                .expect("a test window")
        })
        .collect();

    let proxy = events.create_proxy();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            match parse(&line) {
                Some(command) => {
                    let _ = proxy.send_event(command);
                }
                None => eprintln!("Use minimise <number>, restore <number> or quit."),
            }
        }
        let _ = proxy.send_event(Command::Quit);
    });

    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(Command::Minimise(index)) => {
                if let Some(window) = windows.get(index) {
                    window.set_minimized(true);
                }
            }
            Event::UserEvent(Command::Restore(index)) => {
                if let Some(window) = windows.get(index) {
                    window.set_minimized(false);
                }
            }
            Event::UserEvent(Command::Quit)
            | Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *flow = ControlFlow::Exit,
            _ => {}
        }
    });
}
