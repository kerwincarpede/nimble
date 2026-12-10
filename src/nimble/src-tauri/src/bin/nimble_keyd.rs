//! `nimble-keyd`, the opt-in Wayland keyboard helper. It includes the helper
//! module directly instead of linking Nimble, so the root service carries no
//! desktop, web view or network code.

#[cfg(target_os = "linux")]
#[allow(dead_code)]
#[path = "../keyd/mod.rs"]
mod keyd;

#[cfg(target_os = "linux")]
fn main() {
    std::process::exit(keyd::server::main());
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("nimble-keyd runs only on Linux.");
    std::process::exit(2);
}
