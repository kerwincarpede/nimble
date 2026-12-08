#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod processes;
mod sampler;
#[cfg(target_os = "windows")]
mod windows;

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Reading {
    revision: u64,
    cpu_percent: Option<u8>,
    cpu_history: VecDeque<u8>,
    memory: Option<MemoryReading>,
    memory_history: VecDeque<u8>,
    detail: Option<Detail>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct MemoryReading {
    used_bytes: u64,
    total_bytes: u64,
    used_percent: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    core_load: Vec<Option<u8>>,
    core_counts: Option<CoreCounts>,
    memory: Option<MemoryBreakdown>,
    pressure: Option<Pressure>,
    busiest_apps: Option<Vec<BusyApp>>,
    largest_apps: Option<Vec<MemoryApp>>,
    swap: Option<Swap>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system_monitor: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct MemoryApp {
    pid: i32,
    name: String,
    bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Swap {
    used_bytes: u64,
    total_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct BusyApp {
    pid: i32,
    name: String,
    cpu_tenths: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct CoreCounts {
    performance: u32,
    efficiency: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct MemoryBreakdown {
    apps_bytes: u64,
    wired_bytes: u64,
    compressed_bytes: u64,
    cached_bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
#[serde(rename_all = "camelCase")]
enum Pressure {
    Normal,
    Warning,
    Critical,
}

fn now() -> Duration {
    #[cfg(target_os = "macos")]
    {
        macos::now()
    }
    #[cfg(not(target_os = "macos"))]
    {
        use std::sync::OnceLock;
        use std::time::Instant;

        static EPOCH: OnceLock<Instant> = OnceLock::new();
        EPOCH.get_or_init(Instant::now).elapsed()
    }
}

#[derive(Default)]
struct PlatformReader {
    #[cfg(target_os = "macos")]
    inner: macos::Reader,
    #[cfg(target_os = "windows")]
    inner: windows::Reader,
    #[cfg(target_os = "linux")]
    inner: linux::Reader,
}

impl PlatformReader {
    fn read(&mut self, detail_open: bool) -> sampler::Measurement {
        #[cfg(target_os = "macos")]
        {
            self.inner.read(detail_open).into()
        }
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        {
            self.inner.read(detail_open)
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
        {
            let _ = detail_open;
            sampler::Measurement::default()
        }
    }
}

pub(super) fn start(app: &AppHandle) {
    let sampler = Arc::new(sampler::Sampler::default());
    app.manage(Arc::clone(&sampler));
    let app = app.clone();
    if let Err(error) = std::thread::Builder::new()
        .name("bar-system".into())
        .spawn(move || {
            let mut reader = PlatformReader::default();
            sampler.run(
                |detail_open| reader.read(detail_open),
                |changes| {
                    let handle = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        let targets = system_reading_targets(&handle, changes);
                        if targets.is_empty() {
                            return;
                        }
                        let mut reading = current(&handle);
                        for (label, _) in targets.iter().filter(|(_, open)| *open) {
                            send_reading(&handle, label, &reading);
                        }
                        reading.detail = None;
                        for (label, _) in targets.iter().filter(|(_, open)| !open) {
                            send_reading(&handle, label, &reading);
                        }
                    });
                },
            );
        })
    {
        eprintln!("Could not start the Workspace bar system sampler: {error}");
    }
}

fn system_reading_targets(app: &AppHandle, changes: Changes) -> Vec<(String, bool)> {
    #[cfg(target_os = "macos")]
    {
        super::macos::system_reading_targets(app, changes)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, changes);
        Vec::new()
    }
}

fn has_system_detail(app: &AppHandle, label: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        super::macos::has_system_detail(app, label)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, label);
        false
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) fn set_visible(app: &AppHandle, visible: bool) {
    if let Some(sampler) = app.try_state::<Arc<sampler::Sampler>>() {
        sampler.set_visible(visible);
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) fn needs_catch_up(before: Option<&super::Display>, after: &super::Display) -> bool {
    (before.is_none_or(|display| !shows_cpu(display)) && shows_cpu(after))
        || (before.is_none_or(|display| !shows_memory(display)) && shows_memory(after))
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) fn set_detail_open(app: &AppHandle, open: bool) {
    if let Some(sampler) = app.try_state::<Arc<sampler::Sampler>>() {
        sampler.set_detail_open(open);
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) fn catch_up_panel(app: &AppHandle, label: &str) {
    send_reading(app, label, &current(app));
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) fn send_current(app: &AppHandle, label: &str) {
    let mut reading = current(app);
    reading.detail = None;
    send_reading(app, label, &reading);
}

#[cfg(feature = "desktop-tests")]
pub(crate) fn probe_reading(app: &AppHandle) -> Reading {
    current(app)
}

fn send_reading(app: &AppHandle, label: &str, reading: &Reading) {
    let event = format!("bar://system-reading/{label}");
    let _ = app.emit_to(label, &event, reading);
}

impl Changes {
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(super) fn affects(self, display: &super::Display) -> bool {
        (self.cpu && shows_cpu(display)) || (self.memory && shows_memory(display))
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn enabled(display: &super::Display, id: &str) -> bool {
    display
        .widgets
        .iter()
        .find(|widget| widget.id == id)
        .is_none_or(|widget| widget.enabled)
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn shows_cpu(display: &super::Display) -> bool {
    display.layout != super::layout::Layout::NotchTab.name() && enabled(display, "cpu")
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn shows_memory(display: &super::Display) -> bool {
    display.layout != super::layout::Layout::NotchTab.name()
        && !display.narrow
        && enabled(display, "memory")
}

fn current(app: &AppHandle) -> Reading {
    app.try_state::<Arc<sampler::Sampler>>()
        .map_or_else(Reading::default, |sampler| sampler.current(now()))
}

fn monitor_label() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "Activity Monitor"
    }
    #[cfg(target_os = "windows")]
    {
        windows::MONITOR_NAME
    }
    #[cfg(target_os = "linux")]
    {
        linux::monitor_name().unwrap_or("the system monitor")
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        "the system monitor"
    }
}

fn open_system_monitor() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use crate::runtime::{
            action::{AppId, Platform, Target},
            executor::{Launcher, SystemLauncher, opener},
        };

        let target = Target::App {
            app: AppId::BundleId {
                id: "com.apple.ActivityMonitor".into(),
            },
            folder: None,
            args: Vec::new(),
        };
        let (program, args) =
            opener(Platform::Macos, &target).ok_or("Could not open Activity Monitor.")?;
        SystemLauncher.spawn_detached(&program, &args)
    }
    #[cfg(target_os = "windows")]
    {
        windows::open_system_monitor()
    }
    #[cfg(target_os = "linux")]
    {
        linux::open_system_monitor()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        Err("Could not open the system monitor.".into())
    }
}

#[tauri::command]
pub(crate) fn system_reading(window: tauri::WebviewWindow) -> Result<Reading, String> {
    if !window.label().starts_with("bar-") {
        return Err("This window has no Workspace bar.".into());
    }
    let app = window.app_handle();
    let mut reading = current(app);
    if !has_system_detail(app, window.label()) {
        reading.detail = None;
    }
    Ok(reading)
}

#[tauri::command]
pub(crate) async fn open_activity_monitor(window: tauri::WebviewWindow) -> Result<(), String> {
    if !has_system_detail(window.app_handle(), window.label()) {
        return Err(format!(
            "Open the CPU or Memory panel to launch {}.",
            monitor_label()
        ));
    }
    tauri::async_runtime::spawn_blocking(open_system_monitor)
        .await
        .map_err(|error| error.to_string())?
}

#[cfg_attr(not(target_os = "macos"), allow(unused_imports))]
pub(super) use sampler::Changes;

#[cfg(test)]
mod tests {
    use super::*;

    fn gb(bytes: u64) -> f64 {
        bytes as f64 / (1024.0 * 1024.0 * 1024.0)
    }

    #[test]
    fn reads_live_system_figures_on_this_platform() {
        let sampler = sampler::Sampler::default();
        let mut reader = PlatformReader::default();
        sampler.set_visible(true);
        sampler.set_detail_open(true);

        sampler.sample_measurement(Duration::from_secs(0), |open| reader.read(open));
        std::thread::sleep(Duration::from_millis(200));
        sampler.sample_measurement(Duration::from_secs(2), |open| reader.read(open));

        let reading = sampler.current(Duration::from_secs(2));
        let memory = reading.memory.expect("memory reading");
        assert!(memory.total_bytes > 0);
        assert!(memory.used_bytes <= memory.total_bytes);
        assert!(memory.used_percent <= 100);

        let cpu = reading.cpu_percent.expect("cpu reading");
        assert!(cpu <= 100);

        let detail = reading.detail.expect("detail reading");
        assert!(!detail.core_load.is_empty());
        assert!(detail.largest_apps.is_some());

        #[cfg(not(target_os = "macos"))]
        {
            assert!(detail.core_counts.is_none());
            assert!(detail.memory.is_none());
            assert!(detail.pressure.is_none());
            assert!(!detail.largest_apps.as_ref().unwrap().is_empty());
            assert!(detail.busiest_apps.is_some());
        }
        #[cfg(target_os = "windows")]
        {
            assert_eq!(detail.system_monitor.as_deref(), Some("Task Manager"));
        }
        #[cfg(target_os = "macos")]
        {
            assert!(detail.system_monitor.is_none());
        }

        sampler.set_visible(false);
        assert!(
            sampler
                .sample_measurement(Duration::from_secs(4), |_| panic!("sampler is hidden"))
                .is_none()
        );
    }

    fn print_os_figures() {
        #[cfg(target_os = "linux")]
        {
            if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
                for line in meminfo.lines() {
                    if line.starts_with("MemTotal:")
                        || line.starts_with("MemAvailable:")
                        || line.starts_with("SwapTotal:")
                        || line.starts_with("SwapFree:")
                    {
                        println!("os /proc/meminfo: {line}");
                    }
                }
            }
            if let Ok(output) = std::process::Command::new("free").arg("-h").output() {
                println!("os free -h:\n{}", String::from_utf8_lossy(&output.stdout));
            }
        }
        #[cfg(target_os = "windows")]
        {
            let script = concat!(
                "$cpu = (Get-Counter '\\Processor Information(_Total)\\% Processor Time').CounterSamples[0].CookedValue; ",
                "$os = Get-CimInstance Win32_OperatingSystem; ",
                "$usedGb = ($os.TotalVisibleMemorySize - $os.FreePhysicalMemory) / 1MB; ",
                "$totalGb = $os.TotalVisibleMemorySize / 1MB; ",
                "Write-Output ('os % Processor Time: {0:F1}%' -f $cpu); ",
                "Write-Output ('os Memory: {0:F2} / {1:F2} GB' -f $usedGb, $totalGb); ",
                "$pf = Get-CimInstance Win32_PageFileUsage; ",
                "if ($pf) { ",
                "  $pfUsed = ($pf | Measure-Object CurrentUsage -Sum).Sum / 1024; ",
                "  $pfTotal = ($pf | Measure-Object AllocatedBaseSize -Sum).Sum / 1024; ",
                "  Write-Output ('os Page file: {0:F2} / {1:F2} GB' -f $pfUsed, $pfTotal); ",
                "}"
            );
            if let Ok(output) = std::process::Command::new("powershell")
                .args(["-NoProfile", "-Command", script])
                .output()
            {
                print!("{}", String::from_utf8_lossy(&output.stdout));
            }
        }
        #[cfg(target_os = "macos")]
        {
            if let Ok(output) = std::process::Command::new("sysctl")
                .args(["hw.memsize", "vm.swapusage"])
                .output()
            {
                print!("{}", String::from_utf8_lossy(&output.stdout));
            }
        }
    }

    #[test]
    #[ignore]
    fn live_system_readings() {
        let sampler = sampler::Sampler::default();
        let mut reader = PlatformReader::default();
        sampler.set_visible(true);
        sampler.set_detail_open(true);

        sampler.sample_measurement(Duration::from_secs(0), |open| reader.read(open));
        std::thread::sleep(Duration::from_secs(2));
        sampler.sample_measurement(Duration::from_secs(2), |open| reader.read(open));

        let reading = sampler.current(Duration::from_secs(2));
        println!("nimble cpu: {:?}%", reading.cpu_percent);
        if let Some(memory) = reading.memory {
            println!(
                "nimble memory: {:.2} / {:.2} GB ({}%)",
                gb(memory.used_bytes),
                gb(memory.total_bytes),
                memory.used_percent
            );
        } else {
            println!("nimble memory: unavailable");
        }
        if let Some(detail) = &reading.detail {
            println!(
                "nimble cores ({}): {:?}",
                detail.core_load.len(),
                detail.core_load
            );
            if let Some(swap) = detail.swap {
                println!(
                    "nimble swap: {:.2} / {:.2} GB",
                    gb(swap.used_bytes),
                    gb(swap.total_bytes)
                );
            } else {
                println!("nimble swap: unavailable");
            }
            println!("nimble monitor: {:?}", detail.system_monitor);
            if let Some(apps) = &detail.busiest_apps {
                println!("nimble top cpu:");
                for app in apps {
                    println!(
                        "  {} (pid {}): {:.1}%",
                        app.name,
                        app.pid,
                        f64::from(app.cpu_tenths) / 10.0
                    );
                }
            }
            if let Some(apps) = &detail.largest_apps {
                println!("nimble top memory:");
                for app in apps {
                    println!("  {} (pid {}): {:.2} GB", app.name, app.pid, gb(app.bytes));
                }
            }
        }
        print_os_figures();
        assert!(reading.cpu_percent.is_some());
        assert!(reading.memory.is_some());
    }

    #[test]
    #[ignore]
    fn live_open_system_monitor() {
        open_system_monitor().expect("open system monitor");
    }
}
