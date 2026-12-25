use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;

use windows::Win32::Foundation::{ERROR_SUCCESS, FILETIME, HANDLE};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Performance::{
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
    PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery,
    PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};
use windows::Win32::System::ProcessStatus::{
    ENUM_PAGE_FILE_INFORMATION, EnumPageFilesW, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    PROCESS_MEMORY_COUNTERS_EX, PROCESS_MEMORY_COUNTERS_EX2,
};
use windows::Win32::System::SystemInformation::{
    GetSystemInfo, GlobalMemoryStatusEx, MEMORYSTATUSEX, SYSTEM_INFO,
};
use windows::Win32::System::Threading::GetProcessTimes;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{BOOL, PCWSTR, w};

use crate::win32_handle::{OwnedHandle, open_process};

use super::processes::{NamedProcess, NamedProcessSample, Pid, ProcessSnapshot};
use super::sampler::{
    CpuLoads, CpuSample, DetailMeasurement, Measurement, MemorySample, Wanted, memory_reading,
};
use super::{MemoryReading, Swap};

pub(super) const MONITOR_NAME: &str = "Task Manager";

#[derive(Default)]
pub(super) struct Reader {
    pdh: Option<PdhCpu>,
    page_size: Option<u64>,
}

impl Reader {
    pub(super) fn read(&mut self, wanted: Wanted) -> Measurement {
        if self.pdh.is_none() {
            self.pdh = PdhCpu::open();
        }
        let cpu = self
            .pdh
            .as_mut()
            .filter(|_| wanted.cpu)
            .and_then(|pdh| pdh.sample(wanted.detail))
            .map(CpuSample::Loads);
        let memory = memory().map(MemorySample::Reading);
        let detail = wanted.detail.then(|| {
            let page_size = *self.page_size.get_or_insert_with(system_page_size);
            DetailMeasurement {
                core_counts: None,
                pressure: None,
                processes: process_sample().map(ProcessSnapshot::Grouped),
                swap: page_file(page_size),
                system_monitor: Some(MONITOR_NAME.into()),
            }
        });
        Measurement {
            cpu,
            memory,
            detail,
        }
    }
}

const TOTAL_WIDE: [u16; 6] = [
    b'_' as u16,
    b'T' as u16,
    b'o' as u16,
    b't' as u16,
    b'a' as u16,
    b'l' as u16,
];

struct PdhCpu {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    buffer: Vec<u64>,
}

impl PdhCpu {
    fn open() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != ERROR_SUCCESS.0 {
            return None;
        }
        let mut counter = PDH_HCOUNTER::default();
        let added = unsafe {
            PdhAddEnglishCounterW(
                query,
                w!("\\Processor Information(*)\\% Processor Time"),
                0,
                &mut counter,
            ) == ERROR_SUCCESS.0
                || PdhAddEnglishCounterW(
                    query,
                    w!("\\Processor(*)\\% Processor Time"),
                    0,
                    &mut counter,
                ) == ERROR_SUCCESS.0
        };
        if !added {
            unsafe {
                PdhCloseQuery(query);
            }
            return None;
        }
        Some(Self {
            query,
            counter,
            buffer: Vec::new(),
        })
    }

    fn sample(&mut self, detail_open: bool) -> Option<CpuLoads> {
        if unsafe { PdhCollectQueryData(self.query) } != ERROR_SUCCESS.0 {
            return None;
        }
        let mut buffer_size = 0u32;
        let mut item_count = 0u32;
        let status = unsafe {
            PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut buffer_size,
                &mut item_count,
                None,
            )
        };
        if status != PDH_MORE_DATA || buffer_size == 0 {
            return Some(CpuLoads {
                total: None,
                cores: Vec::new(),
            });
        }
        let words = (buffer_size as usize).div_ceil(size_of::<u64>());
        if self.buffer.len() < words {
            self.buffer.resize(words, 0);
        }
        let status = unsafe {
            PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut buffer_size,
                &mut item_count,
                Some(
                    self.buffer
                        .as_mut_ptr()
                        .cast::<PDH_FMT_COUNTERVALUE_ITEM_W>(),
                ),
            )
        };
        if status != ERROR_SUCCESS.0 {
            return Some(CpuLoads {
                total: None,
                cores: Vec::new(),
            });
        }
        let count = item_count as usize;
        if count.saturating_mul(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>())
            > self.buffer.len() * size_of::<u64>()
        {
            return Some(CpuLoads {
                total: None,
                cores: Vec::new(),
            });
        }
        let items = unsafe {
            std::slice::from_raw_parts(
                self.buffer.as_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>(),
                count,
            )
        };
        if !detail_open {
            let total = items.iter().find_map(|item| {
                if item.szName.is_null() {
                    return None;
                }
                if unsafe { item.szName.as_wide() } != TOTAL_WIDE {
                    return None;
                }
                let valid = item.FmtValue.CStatus == PDH_CSTATUS_VALID_DATA
                    || item.FmtValue.CStatus == PDH_CSTATUS_NEW_DATA;
                valid
                    .then_some(unsafe { item.FmtValue.Anonymous.doubleValue })
                    .and_then(clamp_percent)
            });
            return Some(CpuLoads {
                total,
                cores: Vec::new(),
            });
        }
        let entries = items.iter().filter_map(|item| {
            if item.szName.is_null() {
                return None;
            }
            let name = unsafe { item.szName.to_string() }.ok()?;
            let valid = item.FmtValue.CStatus == PDH_CSTATUS_VALID_DATA
                || item.FmtValue.CStatus == PDH_CSTATUS_NEW_DATA;
            let value = valid
                .then_some(unsafe { item.FmtValue.Anonymous.doubleValue })
                .and_then(clamp_percent);
            Some((name, value))
        });
        Some(parse_pdh_instances(entries))
    }
}

impl Drop for PdhCpu {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}

fn clamp_percent(value: f64) -> Option<u8> {
    value
        .is_finite()
        .then(|| value.clamp(0.0, 100.0).round() as u8)
}

fn parse_core_instance(name: &str) -> Option<(u32, u32)> {
    if let Some((group, core)) = name.split_once(',') {
        Some((group.parse().ok()?, core.parse().ok()?))
    } else {
        Some((0, name.parse().ok()?))
    }
}

fn parse_pdh_instances(entries: impl IntoIterator<Item = (String, Option<u8>)>) -> CpuLoads {
    let mut total = None;
    let mut cores = Vec::new();
    for (name, value) in entries {
        if name == "_Total" {
            total = value;
        } else if let Some(key) = parse_core_instance(&name) {
            cores.push((key, value));
        }
    }
    cores.sort_unstable_by_key(|&(key, _)| key);
    CpuLoads {
        total,
        cores: cores.into_iter().map(|(_, value)| value).collect(),
    }
}

fn memory() -> Option<MemoryReading> {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..MEMORYSTATUSEX::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut status) }.ok()?;
    let total = status.ullTotalPhys;
    let used = total.saturating_sub(status.ullAvailPhys);
    memory_reading(used, total)
}

fn system_page_size() -> u64 {
    let mut info = SYSTEM_INFO::default();
    unsafe { GetSystemInfo(&mut info) };
    u64::from(info.dwPageSize)
}

#[derive(Default)]
struct PageFileTotals {
    total_pages: u64,
    used_pages: u64,
}

unsafe extern "system" fn accumulate_page_file(
    context: *mut c_void,
    info: *mut ENUM_PAGE_FILE_INFORMATION,
    _filename: PCWSTR,
) -> BOOL {
    if !context.is_null() && !info.is_null() {
        let totals = unsafe { &mut *context.cast::<PageFileTotals>() };
        let info = unsafe { &*info };
        totals.total_pages = totals.total_pages.saturating_add(info.TotalSize as u64);
        totals.used_pages = totals.used_pages.saturating_add(info.TotalInUse as u64);
    }
    BOOL(1)
}

fn page_file(page_size: u64) -> Option<Swap> {
    if page_size == 0 {
        return None;
    }
    let mut totals = PageFileTotals::default();
    unsafe {
        EnumPageFilesW(
            Some(accumulate_page_file),
            ptr::from_mut(&mut totals).cast::<c_void>(),
        )
    }
    .ok()?;
    let total_bytes = totals.total_pages.saturating_mul(page_size);
    (total_bytes > 0).then(|| Swap {
        used_bytes: totals.used_pages.saturating_mul(page_size),
        total_bytes,
    })
}

fn filetime_u64(time: FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

fn choose_working_set(private_working_set: u64, working_set: u64) -> u64 {
    if private_working_set > 0 {
        private_working_set
    } else {
        working_set
    }
}

fn process_memory(handle: HANDLE) -> u64 {
    let mut ex2 = PROCESS_MEMORY_COUNTERS_EX2 {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
        ..PROCESS_MEMORY_COUNTERS_EX2::default()
    };
    if unsafe {
        GetProcessMemoryInfo(
            handle,
            ptr::from_mut(&mut ex2).cast::<PROCESS_MEMORY_COUNTERS>(),
            ex2.cb,
        )
    }
    .is_ok()
    {
        return choose_working_set(ex2.PrivateWorkingSetSize as u64, ex2.WorkingSetSize as u64);
    }
    let mut ex = PROCESS_MEMORY_COUNTERS_EX {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..PROCESS_MEMORY_COUNTERS_EX::default()
    };
    if unsafe {
        GetProcessMemoryInfo(
            handle,
            ptr::from_mut(&mut ex).cast::<PROCESS_MEMORY_COUNTERS>(),
            ex.cb,
        )
    }
    .is_ok()
    {
        return ex.WorkingSetSize as u64;
    }
    0
}

fn strip_exe_suffix(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.len() > 4 && trimmed.as_bytes()[trimmed.len() - 4..].eq_ignore_ascii_case(b".exe") {
        trimmed[..trimmed.len() - 4].to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn exe_name(buffer: &[u16]) -> String {
    let len = buffer
        .iter()
        .position(|&ch| ch == 0)
        .unwrap_or(buffer.len());
    strip_exe_suffix(&String::from_utf16_lossy(&buffer[..len]))
}

fn process_sample() -> Option<NamedProcessSample> {
    let snapshot = OwnedHandle(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }.ok()?);
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..PROCESSENTRY32W::default()
    };
    let time = (super::now().as_nanos() / 100) as u64;
    let mut processes = HashMap::new();
    let mut found = unsafe { Process32FirstW(snapshot.0, &mut entry) };
    while found.is_ok() {
        let raw_pid = entry.th32ProcessID;
        if raw_pid > 0
            && let Ok(pid) = Pid::try_from(raw_pid)
            && let Some(handle) = open_process(raw_pid)
        {
            let mut creation = FILETIME::default();
            let mut exit = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            if unsafe {
                GetProcessTimes(handle.0, &mut creation, &mut exit, &mut kernel, &mut user)
            }
            .is_ok()
            {
                let display_name = exe_name(&entry.szExeFile);
                if !display_name.is_empty() {
                    let group_key = display_name.to_ascii_lowercase();
                    processes.insert(
                        pid,
                        NamedProcess {
                            group_key,
                            display_name,
                            started: filetime_u64(creation),
                            cpu_time: filetime_u64(kernel).saturating_add(filetime_u64(user)),
                            memory_bytes: process_memory(handle.0),
                        },
                    );
                }
            }
        }
        found = unsafe { Process32NextW(snapshot.0, &mut entry) };
    }
    Some(NamedProcessSample { time, processes })
}

pub(super) fn open_system_monitor() -> Result<(), String> {
    let com_initialized =
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
    let instance = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            w!("taskmgr.exe"),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if com_initialized {
        unsafe { CoUninitialize() };
    }
    if instance.0.addr() > 32 {
        Ok(())
    } else {
        Err("Could not open Task Manager.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_processor_information_and_legacy_processor_instances() {
        let parsed = parse_pdh_instances([
            ("0,2".into(), Some(30)),
            ("_Total".into(), Some(25)),
            ("0,_Total".into(), Some(25)),
            ("1,0".into(), Some(40)),
            ("0,0".into(), Some(10)),
            ("0,1".into(), None),
        ]);
        assert_eq!(parsed.total, Some(25));
        assert_eq!(parsed.cores, [Some(10), None, Some(30), Some(40)]);

        let legacy = parse_pdh_instances([
            ("1".into(), Some(60)),
            ("_Total".into(), Some(45)),
            ("0".into(), Some(30)),
        ]);
        assert_eq!(legacy.total, Some(45));
        assert_eq!(legacy.cores, [Some(30), Some(60)]);
    }

    #[test]
    fn clamps_pdh_percentages_and_rejects_non_finite_values() {
        assert_eq!(clamp_percent(-0.4), Some(0));
        assert_eq!(clamp_percent(42.6), Some(43));
        assert_eq!(clamp_percent(100.8), Some(100));
        assert_eq!(clamp_percent(f64::NAN), None);
        assert_eq!(clamp_percent(f64::INFINITY), None);
    }

    #[test]
    fn strips_exe_suffix_case_insensitively_without_emptying_name() {
        assert_eq!(strip_exe_suffix("Code.exe"), "Code");
        assert_eq!(strip_exe_suffix("CHROME.EXE"), "CHROME");
        assert_eq!(strip_exe_suffix("アプリ.exe"), "アプリ");
        assert_eq!(strip_exe_suffix("アプリ名"), "アプリ名");
        assert_eq!(strip_exe_suffix(".exe"), ".exe");
        assert_eq!(strip_exe_suffix("System"), "System");
    }

    #[test]
    fn prefers_private_working_set_and_falls_back_to_working_set() {
        assert_eq!(choose_working_set(120, 400), 120);
        assert_eq!(choose_working_set(0, 400), 400);
        assert_eq!(choose_working_set(0, 0), 0);
    }
}
