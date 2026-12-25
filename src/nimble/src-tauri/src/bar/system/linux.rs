use std::collections::HashMap;
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::runtime::executor::{Launcher, SystemLauncher, command_search_path};

use super::processes::{NamedProcess, NamedProcessSample, Pid, ProcessSnapshot};
use super::sampler::{
    CpuSample, CpuTicks64, DetailMeasurement, Measurement, MemorySample, Wanted, memory_reading,
};
use super::{MemoryReading, Swap};

pub(super) struct Reader {
    proc_root: PathBuf,
    page_size: u64,
    clk_tck: u64,
}

impl Default for Reader {
    fn default() -> Self {
        let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        let clk_tck = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        Self {
            proc_root: PathBuf::from("/proc"),
            page_size: u64::try_from(page_size).unwrap_or(4096).max(1),
            clk_tck: u64::try_from(clk_tck).unwrap_or(100).max(1),
        }
    }
}

impl Reader {
    pub(super) fn read(&mut self, wanted: Wanted) -> Measurement {
        let cpu = wanted
            .cpu
            .then(|| read_cpu(&self.proc_root))
            .flatten()
            .map(CpuSample::Ticks64);
        let (memory, swap) = read_meminfo(&self.proc_root);
        let detail = wanted.detail.then(|| DetailMeasurement {
            core_counts: None,
            pressure: None,
            processes: read_processes(
                &self.proc_root,
                self.page_size,
                self.clk_tck,
                super::now().as_nanos() as u64,
            )
            .map(ProcessSnapshot::Grouped),
            swap,
            system_monitor: detect_system_monitor().map(|monitor| monitor.label.to_owned()),
        });
        Measurement {
            cpu,
            memory: memory.map(MemorySample::Reading),
            detail,
        }
    }
}

fn read_cpu(proc_root: &Path) -> Option<Vec<CpuTicks64>> {
    let contents = fs::read_to_string(proc_root.join("stat")).ok()?;
    parse_proc_stat(&contents)
}

fn parse_proc_stat(contents: &str) -> Option<Vec<CpuTicks64>> {
    let mut cores = Vec::new();
    for line in contents.lines() {
        let mut parts = line.split_whitespace();
        let Some(label) = parts.next() else {
            continue;
        };
        let Some(suffix) = label.strip_prefix("cpu") else {
            continue;
        };
        if suffix.is_empty() {
            continue;
        }
        let Ok(index) = suffix.parse::<u32>() else {
            continue;
        };
        let user: u64 = parts.next().and_then(|v| v.parse().ok())?;
        let nice: u64 = parts.next().and_then(|v| v.parse().ok())?;
        let system: u64 = parts.next().and_then(|v| v.parse().ok())?;
        let idle: u64 = parts.next().and_then(|v| v.parse().ok())?;
        let iowait: u64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let irq: u64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let softirq: u64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let steal: u64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let busy = user
            .saturating_add(nice)
            .saturating_add(system)
            .saturating_add(irq)
            .saturating_add(softirq)
            .saturating_add(steal);
        let idle = idle.saturating_add(iowait);
        cores.push(CpuTicks64 {
            id: index,
            busy,
            idle,
        });
    }
    if cores.is_empty() {
        return None;
    }
    cores.sort_unstable_by_key(|core| core.id);
    Some(cores)
}

fn read_meminfo(proc_root: &Path) -> (Option<MemoryReading>, Option<Swap>) {
    let Ok(contents) = fs::read_to_string(proc_root.join("meminfo")) else {
        return (None, None);
    };
    parse_meminfo(&contents)
}

fn parse_meminfo(contents: &str) -> (Option<MemoryReading>, Option<Swap>) {
    let mut mem_total = None;
    let mut mem_available = None;
    let mut swap_total = None;
    let mut swap_free = None;
    for line in contents.lines() {
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let value = rest
            .split_whitespace()
            .next()
            .and_then(|raw| raw.parse::<u64>().ok())
            .map(|kib| kib.saturating_mul(1024));
        match key {
            "MemTotal" => mem_total = value,
            "MemAvailable" => mem_available = value,
            "SwapTotal" => swap_total = value,
            "SwapFree" => swap_free = value,
            _ => {}
        }
    }
    let memory = mem_total
        .zip(mem_available)
        .and_then(|(total, available)| memory_reading(total.saturating_sub(available), total));
    let swap = swap_total
        .zip(swap_free)
        .filter(|&(total, _)| total > 0)
        .map(|(total, free)| Swap {
            used_bytes: total.saturating_sub(free),
            total_bytes: total,
        });
    (memory, swap)
}

struct ProcStatEntry {
    comm: String,
    utime: u64,
    stime: u64,
    starttime: u64,
}

fn parse_proc_pid_stat(contents: &str) -> Option<ProcStatEntry> {
    let open = contents.find('(')?;
    let close = contents.rfind(')')?;
    if close <= open {
        return None;
    }
    let comm = contents[open + 1..close].trim().to_owned();
    let mut fields = contents[close + 1..].split_whitespace();
    let utime: u64 = fields.nth(11)?.parse().ok()?;
    let stime: u64 = fields.next()?.parse().ok()?;
    let starttime: u64 = fields.nth(6)?.parse().ok()?;
    let vsize: u64 = fields.next()?.parse().ok()?;
    fields.next()?;
    if vsize == 0 {
        return None;
    }
    Some(ProcStatEntry {
        comm,
        utime,
        stime,
        starttime,
    })
}

fn parse_proc_pid_statm(contents: &str) -> Option<u64> {
    let mut parts = contents.split_whitespace();
    let _size: u64 = parts.next()?.parse().ok()?;
    let resident: u64 = parts.next()?.parse().ok()?;
    let shared: u64 = parts.next()?.parse().ok()?;
    Some(resident.saturating_sub(shared))
}

fn program_name(comm: &str, cmdline: Option<&[u8]>) -> String {
    if let Some(bytes) = cmdline
        && let Some(first) = bytes.split(|&byte| byte == 0).next()
        && !first.is_empty()
    {
        let argv0 = String::from_utf8_lossy(first);
        let argv0 = argv0.trim();
        if !argv0.is_empty()
            && argv0 != "/proc/self/exe"
            && !argv0.contains('\n')
            && !argv0.contains(": ")
            && !argv0.contains(" -")
        {
            let base = argv0.rsplit('/').next().unwrap_or(argv0);
            let base = base.trim_start_matches(['-', '@']);
            if !base.is_empty() && !base.contains(char::is_whitespace) && !base.contains(':') {
                return base.to_owned();
            }
        }
    }
    comm.trim().to_owned()
}

fn read_processes(
    proc_root: &Path,
    page_size: u64,
    clk_tck: u64,
    time_ns: u64,
) -> Option<NamedProcessSample> {
    let entries = fs::read_dir(proc_root).ok()?;
    let mut processes = HashMap::new();
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(pid) = file_name.to_str().and_then(|name| name.parse::<Pid>().ok()) else {
            continue;
        };
        if pid <= 0 {
            continue;
        }
        let dir = entry.path();
        let Ok(stat_bytes) = fs::read(dir.join("stat")) else {
            continue;
        };
        let stat = String::from_utf8_lossy(&stat_bytes);
        let Some(parsed) = parse_proc_pid_stat(&stat) else {
            continue;
        };
        let cmdline = fs::read(dir.join("cmdline")).ok();
        let display_name = program_name(&parsed.comm, cmdline.as_deref());
        if display_name.is_empty() {
            continue;
        }
        let private_pages = fs::read_to_string(dir.join("statm"))
            .ok()
            .and_then(|contents| parse_proc_pid_statm(&contents))
            .unwrap_or(0);
        let total_ticks = parsed.utime.saturating_add(parsed.stime);
        let cpu_time = ((u128::from(total_ticks) * 1_000_000_000) / u128::from(clk_tck)) as u64;
        processes.insert(
            pid,
            NamedProcess {
                group_key: display_name.clone(),
                display_name,
                started: parsed.starttime,
                cpu_time,
                memory_bytes: private_pages.saturating_mul(page_size),
            },
        );
    }
    Some(NamedProcessSample {
        time: time_ns,
        processes,
    })
}

#[derive(Clone, Copy)]
struct MonitorCandidate {
    label: &'static str,
    binary: &'static str,
    desktop_ids: &'static [&'static str],
}

const GNOME_MONITOR: MonitorCandidate = MonitorCandidate {
    label: "System Monitor",
    binary: "gnome-system-monitor",
    desktop_ids: &["org.gnome.SystemMonitor", "gnome-system-monitor"],
};
const PLASMA_MONITOR: MonitorCandidate = MonitorCandidate {
    label: "System Monitor",
    binary: "plasma-systemmonitor",
    desktop_ids: &["org.kde.plasma-systemmonitor"],
};
const KSYSGUARD: MonitorCandidate = MonitorCandidate {
    label: "System Monitor",
    binary: "ksysguard",
    desktop_ids: &["org.kde.ksysguard"],
};
const XFCE_MONITOR: MonitorCandidate = MonitorCandidate {
    label: "Task Manager",
    binary: "xfce4-taskmanager",
    desktop_ids: &["xfce4-taskmanager"],
};
const MATE_MONITOR: MonitorCandidate = MonitorCandidate {
    label: "System Monitor",
    binary: "mate-system-monitor",
    desktop_ids: &["mate-system-monitor"],
};
const QPS_MONITOR: MonitorCandidate = MonitorCandidate {
    label: "System Monitor",
    binary: "qps",
    desktop_ids: &["qps"],
};
const LXTASK_MONITOR: MonitorCandidate = MonitorCandidate {
    label: "Task Manager",
    binary: "lxtask",
    desktop_ids: &["lxtask"],
};
const MISSION_CENTER: MonitorCandidate = MonitorCandidate {
    label: "Mission Center",
    binary: "missioncenter",
    desktop_ids: &["io.missioncenter.MissionCenter"],
};
const RESOURCES: MonitorCandidate = MonitorCandidate {
    label: "Resources",
    binary: "resources",
    desktop_ids: &["net.nokyan.Resources"],
};

#[derive(Clone, Debug, PartialEq, Eq)]
struct SystemMonitor {
    label: &'static str,
    program: String,
    args: Vec<String>,
}

fn desktop_candidates(desktop: Option<&str>) -> Vec<MonitorCandidate> {
    let mut candidates = Vec::new();
    let mut push = |candidate: MonitorCandidate| {
        if !candidates
            .iter()
            .any(|existing: &MonitorCandidate| existing.binary == candidate.binary)
        {
            candidates.push(candidate);
        }
    };
    if let Some(desktop) = desktop {
        for part in desktop.split(':') {
            match part.trim().to_ascii_lowercase().as_str() {
                "kde" => {
                    push(PLASMA_MONITOR);
                    push(KSYSGUARD);
                }
                "gnome" | "ubuntu" | "cinnamon" | "x-cinnamon" | "budgie" | "unity"
                | "pantheon" => {
                    push(GNOME_MONITOR);
                }
                "xfce" => push(XFCE_MONITOR),
                "mate" => push(MATE_MONITOR),
                "lxqt" => {
                    push(QPS_MONITOR);
                    push(LXTASK_MONITOR);
                }
                "lxde" => push(LXTASK_MONITOR),
                _ => {}
            }
        }
    }
    push(MISSION_CENTER);
    push(RESOURCES);
    candidates
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path)
        .map(|metadata| metadata.is_file() && (metadata.permissions().mode() & 0o111) != 0)
        .unwrap_or(false)
}

pub(in crate::bar) fn find_binary(binary: &str, path_dirs: &[PathBuf]) -> Option<PathBuf> {
    path_dirs
        .iter()
        .map(|dir| dir.join(binary))
        .find(|path| is_executable(path))
}

fn has_desktop_entry(id: &str, data_dirs: &[PathBuf]) -> bool {
    let filename = format!("{id}.desktop");
    data_dirs
        .iter()
        .any(|dir| dir.join("applications").join(&filename).is_file())
}

fn find_system_monitor(
    desktop: Option<&str>,
    path_dirs: &[PathBuf],
    data_dirs: &[PathBuf],
) -> Option<SystemMonitor> {
    let gtk_launch = find_binary("gtk-launch", path_dirs);
    for candidate in desktop_candidates(desktop) {
        if let Some(program) = find_binary(candidate.binary, path_dirs) {
            return Some(SystemMonitor {
                label: candidate.label,
                program: program.to_string_lossy().into_owned(),
                args: Vec::new(),
            });
        }
        if let Some(gtk_launch) = &gtk_launch
            && let Some(desktop_id) = candidate
                .desktop_ids
                .iter()
                .find(|&&id| has_desktop_entry(id, data_dirs))
        {
            return Some(SystemMonitor {
                label: candidate.label,
                program: gtk_launch.to_string_lossy().into_owned(),
                args: vec![(*desktop_id).to_owned()],
            });
        }
    }
    None
}

pub(in crate::bar) fn path_dirs() -> Vec<PathBuf> {
    let search_path = command_search_path(
        env::var_os("PATH").as_deref(),
        env::var_os("HOME").as_deref(),
    );
    env::split_paths(&search_path).collect()
}

fn data_dirs() -> Vec<PathBuf> {
    let home = env::var_os("HOME").map(PathBuf::from);
    let own = env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|home| home.join(".local/share")));
    let shared = env::var_os("XDG_DATA_DIRS")
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    own.into_iter()
        .chain(home.map(|home| home.join(".local/share/flatpak/exports/share")))
        .chain(env::split_paths(&shared))
        .chain(["/var/lib/flatpak/exports/share".into(), "/usr/share".into()])
        .collect()
}

fn detect_system_monitor() -> Option<&'static SystemMonitor> {
    static MONITOR: OnceLock<SystemMonitor> = OnceLock::new();
    if let Some(monitor) = MONITOR.get() {
        return Some(monitor);
    }
    let desktop = env::var("XDG_CURRENT_DESKTOP").ok();
    let found = find_system_monitor(desktop.as_deref(), &path_dirs(), &data_dirs())?;
    Some(MONITOR.get_or_init(|| found))
}

pub(super) fn monitor_name() -> Option<&'static str> {
    detect_system_monitor().map(|monitor| monitor.label)
}

pub(super) fn open_system_monitor() -> Result<(), String> {
    let monitor = detect_system_monitor().ok_or("No system monitor is installed.")?;
    SystemLauncher.spawn_detached(&monitor.program, &monitor.args)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stat_line(
        pid: Pid,
        comm: &str,
        utime: u64,
        stime: u64,
        starttime: u64,
        vsize: u64,
        rss: i64,
    ) -> String {
        format!(
            "{pid} ({comm}) S 1 1 1 0 -1 4194304 0 0 0 0 {utime} {stime} 0 0 20 0 1 0 {starttime} {vsize} {rss} 0"
        )
    }

    fn write_executable(dir: &Path, name: &str) {
        let path = dir.join(name);
        fs::write(&path, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn parses_recorded_proc_stat_with_non_contiguous_cores_and_ignores_guest_columns() {
        let recorded = "\
cpu  78678750 382358 11008038 1736509218 1788766 0 458991 0 999999 888888
cpu8 100 20 30 400 50 1 2 3 999 888
cpu3 10 2 3 40 5 1 1 1 500 500
intr 12345
";
        let ticks = parse_proc_stat(recorded).unwrap();
        assert_eq!(
            ticks,
            [
                CpuTicks64 {
                    id: 3,
                    busy: 18,
                    idle: 45,
                },
                CpuTicks64 {
                    id: 8,
                    busy: 156,
                    idle: 450,
                },
            ]
        );
        assert!(parse_proc_stat("cpu  1 2 3 4\n").is_none());
        assert!(parse_proc_stat("").is_none());
    }

    #[test]
    fn parses_recorded_meminfo_and_omits_missing_values() {
        let recorded = "\
MemTotal:       16384000 kB
MemFree:         2048000 kB
MemAvailable:   10240000 kB
SwapTotal:       4096000 kB
SwapFree:        3072000 kB
";
        let (memory, swap) = parse_meminfo(recorded);
        assert_eq!(
            memory,
            Some(MemoryReading {
                used_bytes: 6_144_000 * 1024,
                total_bytes: 16_384_000 * 1024,
                used_percent: 38,
            })
        );
        assert_eq!(
            swap,
            Some(Swap {
                used_bytes: 1_024_000 * 1024,
                total_bytes: 4_096_000 * 1024,
            })
        );

        let missing_available = "MemTotal: 16384000 kB\nMemFree: 2048000 kB\n";
        let (memory, swap) = parse_meminfo(missing_available);
        assert_eq!(memory, None);
        assert_eq!(swap, None);

        let missing_swap_free = "MemTotal: 1000 kB\nMemAvailable: 250 kB\nSwapTotal: 500 kB\n";
        let (memory, swap) = parse_meminfo(missing_swap_free);
        assert_eq!(memory.unwrap().used_percent, 75);
        assert_eq!(swap, None);

        let no_swap = "MemTotal: 1000 kB\nMemAvailable: 250 kB\nSwapTotal: 0 kB\nSwapFree: 0 kB\n";
        let (_, swap) = parse_meminfo(no_swap);
        assert_eq!(swap, None);
    }

    #[test]
    fn parses_proc_pid_stat_with_parentheses_and_skips_kernel_threads() {
        let tricky = stat_line(42, "foo (bar) baz", 15, 5, 9001, 4096, 128);
        let parsed = parse_proc_pid_stat(&tricky).unwrap();
        assert_eq!(parsed.comm, "foo (bar) baz");
        assert_eq!(parsed.utime, 15);
        assert_eq!(parsed.stime, 5);
        assert_eq!(parsed.starttime, 9001);

        let kthread = stat_line(2, "kworker/u16:2", 50, 50, 1, 0, 0);
        assert!(parse_proc_pid_stat(&kthread).is_none());
        assert!(parse_proc_pid_stat("malformed").is_none());

        assert_eq!(parse_proc_pid_statm("5000 1200 900 10 0 20 0"), Some(300));
        assert_eq!(parse_proc_pid_statm("5000 100 200"), Some(0));
        assert_eq!(parse_proc_pid_statm("5000 100"), None);
    }

    #[test]
    fn resolves_program_names_from_cmdline_and_falls_back_to_comm() {
        assert_eq!(
            program_name(
                "Isolated Web Co",
                Some(b"/usr/lib/firefox/firefox\0-contentproc\0")
            ),
            "firefox"
        );
        assert_eq!(
            program_name(
                "systemd-resolve",
                Some(b"/usr/lib/systemd/systemd-resolved\0")
            ),
            "systemd-resolved"
        );
        assert_eq!(program_name("bash", Some(b"-bash\0")), "bash");
        assert_eq!(
            program_name("dbus-daemon", Some(b"@dbus-daemon\0")),
            "dbus-daemon"
        );
        assert_eq!(
            program_name("sshd", Some(b"sshd: /usr/sbin/sshd -D [listener]\0")),
            "sshd"
        );
        assert_eq!(program_name("sshd", Some(b"sshd: user@pts/0\0")), "sshd");
        assert_eq!(
            program_name("sshd-session", Some(b"sshd-session: user@pts/0\0")),
            "sshd-session"
        );
        assert_eq!(
            program_name(
                "chrome",
                Some(
                    b"/opt/google/chrome/chrome --type=renderer --user-data-dir=/home/a/profile\0"
                )
            ),
            "chrome"
        );
        assert_eq!(
            program_name(
                "avahi-daemon",
                Some(b"avahi-daemon: running [host.local]\0")
            ),
            "avahi-daemon"
        );
        assert_eq!(
            program_name("code", Some(b"/proc/self/exe\0--type=renderer\0")),
            "code"
        );
        assert_eq!(program_name("ghostty", None), "ghostty");
        assert_eq!(program_name("ghostty", Some(b"")), "ghostty");
    }

    #[test]
    fn reads_recorded_proc_tree_skipping_vanished_and_denied_processes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        let write_proc = |pid: Pid, stat: &str, statm: Option<&str>, cmdline: Option<&[u8]>| {
            let pdir = root.join(pid.to_string());
            fs::create_dir_all(&pdir).unwrap();
            fs::write(pdir.join("stat"), stat).unwrap();
            if let Some(m) = statm {
                fs::write(pdir.join("statm"), m).unwrap();
            }
            if let Some(cmd) = cmdline {
                fs::write(pdir.join("cmdline"), cmd).unwrap();
            }
        };

        write_proc(
            10,
            &stat_line(10, "firefox", 100, 20, 10, 8192, 500),
            Some("4000 500 200 0 0 0 0"),
            Some(b"/usr/lib/firefox/firefox\0"),
        );
        write_proc(
            11,
            &stat_line(11, "Isolated Web Co", 50, 10, 10, 8192, 700),
            Some("4000 700 200 0 0 0 0"),
            Some(b"/usr/lib/firefox/firefox\0-contentproc\0"),
        );
        write_proc(
            20,
            &stat_line(20, "foo (bar)", 10, 0, 20, 4096, 300),
            Some("2000 300 50 0 0 0 0"),
            None,
        );
        write_proc(
            25,
            &stat_line(25, "postgres", 0, 0, 25, 8192, 100_050),
            Some("200000 100050 100000 0 0 0 0"),
            Some(b"/usr/lib/postgresql/bin/postgres\0"),
        );
        write_proc(
            26,
            &stat_line(26, "postgres", 0, 0, 26, 8192, 100_050),
            Some("200000 100050 100000 0 0 0 0"),
            Some(b"/usr/lib/postgresql/bin/postgres\0"),
        );
        write_proc(
            27,
            &stat_line(27, "no-statm", 0, 0, 27, 4096, 999),
            None,
            None,
        );
        write_proc(
            2,
            &stat_line(2, "kworker/0:1", 500, 500, 1, 0, 0),
            Some("0 0 0 0 0 0 0"),
            None,
        );
        fs::create_dir_all(root.join("999")).unwrap();
        fs::create_dir_all(root.join("self")).unwrap();

        let cyrillic_dir = root.join("55");
        fs::create_dir_all(&cyrillic_dir).unwrap();
        let mut cyrillic_stat = Vec::from(
            b"55 (\xd0\xbf\xd1\x80\xd0\xbe\xd1\x86\xd0\xb5\xd1\x81\xd1\x81\xd0) ".as_slice(),
        );
        cyrillic_stat
            .extend_from_slice(b"S 1 1 1 0 -1 4194304 0 0 0 0 20 10 0 0 20 0 1 0 55 4096 100 0");
        fs::write(cyrillic_dir.join("stat"), &cyrillic_stat).unwrap();
        fs::write(cyrillic_dir.join("statm"), "1000 100 20 0 0 0 0").unwrap();

        let denied_dir = root.join("30");
        fs::create_dir_all(&denied_dir).unwrap();
        let denied_stat = denied_dir.join("stat");
        fs::write(
            &denied_stat,
            stat_line(30, "secret", 999, 999, 30, 4096, 999),
        )
        .unwrap();
        let denied_cmd_dir = root.join("31");
        fs::create_dir_all(&denied_cmd_dir).unwrap();
        fs::write(
            denied_cmd_dir.join("stat"),
            stat_line(31, "protected", 5, 5, 31, 4096, 100),
        )
        .unwrap();
        let denied_cmd = denied_cmd_dir.join("cmdline");
        fs::write(&denied_cmd, b"/usr/bin/should-not-read\0").unwrap();

        let non_root = unsafe { libc::geteuid() } != 0;
        if non_root {
            fs::set_permissions(&denied_stat, fs::Permissions::from_mode(0o000)).unwrap();
            fs::set_permissions(&denied_cmd, fs::Permissions::from_mode(0o000)).unwrap();
        }

        let before = read_processes(root, 4096, 100, 0).unwrap();

        write_proc(
            10,
            &stat_line(10, "firefox", 140, 30, 10, 8192, 500),
            Some("4000 500 200 0 0 0 0"),
            Some(b"/usr/lib/firefox/firefox\0"),
        );
        write_proc(
            11,
            &stat_line(11, "Isolated Web Co", 100, 10, 10, 8192, 700),
            Some("4000 700 200 0 0 0 0"),
            Some(b"/usr/lib/firefox/firefox\0-contentproc\0"),
        );
        write_proc(
            20,
            &stat_line(20, "foo (bar)", 60, 0, 20, 4096, 300),
            Some("2000 300 50 0 0 0 0"),
            None,
        );

        let after = read_processes(root, 4096, 100, 2_000_000_000).unwrap();

        if non_root {
            fs::set_permissions(&denied_stat, fs::Permissions::from_mode(0o644)).unwrap();
            fs::set_permissions(&denied_cmd, fs::Permissions::from_mode(0o644)).unwrap();
        }

        assert!(!after.processes.contains_key(&2));
        assert!(!after.processes.contains_key(&999));
        assert!(after.processes.contains_key(&55));
        assert_eq!(after.processes[&55].memory_bytes, 80 * 4096);
        assert_eq!(after.processes[&27].memory_bytes, 0);
        if non_root {
            assert!(!after.processes.contains_key(&30));
            assert_eq!(after.processes[&31].display_name, "protected");
        }

        let busiest = after.busiest(&before, 2).unwrap();
        assert_eq!(busiest[0].name, "firefox");
        assert_eq!(busiest[0].pid, 10);
        assert_eq!(busiest[0].cpu_tenths, 250);
        assert_eq!(busiest[1].name, "foo (bar)");
        assert_eq!(busiest[1].cpu_tenths, 125);

        let largest = after.largest();
        assert_eq!(largest[0].name, "firefox");
        assert_eq!(largest[0].bytes, 800 * 4096);
        assert_eq!(largest[1].name, "foo (bar)");
        assert_eq!(largest[1].bytes, 250 * 4096);
        let postgres = largest.iter().find(|app| app.name == "postgres").unwrap();
        assert_eq!(postgres.bytes, 100 * 4096);
        assert!(largest.iter().all(|app| app.name != "no-statm"));
    }

    #[test]
    fn picks_desktop_monitor_then_mission_center_then_resources_or_none() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        let data = dir.path().join("share");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(data.join("applications")).unwrap();
        let path_dirs = [bin.clone()];
        let data_dirs = [data.clone()];

        assert_eq!(
            find_system_monitor(Some("ubuntu:GNOME"), &path_dirs, &data_dirs),
            None
        );

        write_executable(&bin, "resources");
        assert_eq!(
            find_system_monitor(Some("KDE"), &path_dirs, &data_dirs),
            Some(SystemMonitor {
                label: "Resources",
                program: bin.join("resources").to_string_lossy().into_owned(),
                args: Vec::new(),
            })
        );

        write_executable(&bin, "gtk-launch");
        fs::write(
            data.join("applications/io.missioncenter.MissionCenter.desktop"),
            "[Desktop Entry]\n",
        )
        .unwrap();
        assert_eq!(
            find_system_monitor(Some("KDE"), &path_dirs, &data_dirs),
            Some(SystemMonitor {
                label: "Mission Center",
                program: bin.join("gtk-launch").to_string_lossy().into_owned(),
                args: vec!["io.missioncenter.MissionCenter".into()],
            })
        );

        write_executable(&bin, "plasma-systemmonitor");
        assert_eq!(
            find_system_monitor(Some("KDE"), &path_dirs, &data_dirs),
            Some(SystemMonitor {
                label: "System Monitor",
                program: bin
                    .join("plasma-systemmonitor")
                    .to_string_lossy()
                    .into_owned(),
                args: Vec::new(),
            })
        );

        write_executable(&bin, "gnome-system-monitor");
        assert_eq!(
            find_system_monitor(Some("ubuntu:GNOME"), &path_dirs, &data_dirs)
                .unwrap()
                .program,
            bin.join("gnome-system-monitor").to_string_lossy()
        );

        write_executable(&bin, "xfce4-taskmanager");
        assert_eq!(
            find_system_monitor(Some("XFCE"), &path_dirs, &data_dirs)
                .unwrap()
                .label,
            "Task Manager"
        );
    }
}
