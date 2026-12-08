#[cfg(windows)]
fn main() {
    std::process::exit(nimble_lib::manager::dispatch().unwrap_or_else(open_app));
}

#[cfg(windows)]
fn open_app() -> i32 {
    use std::process::{Command, Stdio};
    use windows::Win32::{
        Foundation::{HANDLE_FLAG_INHERIT, HANDLE_FLAGS, SetHandleInformation},
        System::Console::{GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE},
        UI::WindowsAndMessaging::AllowSetForegroundWindow,
    };

    for stream in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        if let Ok(handle) = unsafe { GetStdHandle(stream) } {
            let _ = unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0)) };
        }
    }
    let opened = std::env::current_exe().and_then(|exe| {
        Command::new(exe.with_file_name("nimble.exe"))
            .args(std::env::args_os().skip(1))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
    });
    match opened {
        Ok(app) => {
            let _ = unsafe { AllowSetForegroundWindow(app.id()) };
            0
        }
        Err(error) => {
            eprintln!("Could not open Nimble: {error}");
            1
        }
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This program is for Windows. Use nimble instead.");
    std::process::exit(1);
}
