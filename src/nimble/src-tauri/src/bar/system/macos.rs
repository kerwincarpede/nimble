use std::cell::OnceCell;
use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::mem::{MaybeUninit, offset_of, size_of};
use std::sync::OnceLock;
use std::time::Duration;
use std::{ptr, slice};

use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::data::CFData;
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSApplicationActivationPolicy, NSWorkspace};

use super::processes::{Pid, Process, ProcessSample};
use super::sampler::{CpuTicks, DetailSample, MemoryPages, Sample, Wanted, pressure_level};
use super::{CoreCount, CoreKind, Swap};

pub(super) fn now() -> Duration {
    let mut time = MaybeUninit::<libc::timespec>::uninit();
    let result = unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC_RAW, time.as_mut_ptr()) };
    assert_eq!(result, 0, "Could not read the monotonic clock");
    let time = unsafe { time.assume_init() };
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

#[derive(Default)]
pub(super) struct Reader {
    host: Option<Host>,
    cores: OnceCell<Option<Cores>>,
}

impl Reader {
    pub(super) fn read(&mut self, wanted: Wanted) -> Sample {
        let host = self.host.get_or_insert_with(Host::new);
        let ticks = wanted.cpu.then(|| host.cpu_ticks()).flatten();
        let cores = self.cores.get_or_init(cores).as_ref().filter(|cores| {
            ticks
                .as_ref()
                .is_none_or(|ticks| ticks.len() == cores.fastest_first.len())
        });
        Sample {
            cpu: ticks.map(|ticks| match cores {
                Some(cores) => arranged(&ticks, &cores.fastest_first),
                None => ticks,
            }),
            memory: host.memory_pages(),
            detail: wanted.detail.then(|| DetailSample {
                core_counts: cores.map(|cores| cores.counts.clone()),
                pressure: sysctl_u32(c"kern.memorystatus_vm_pressure_level")
                    .and_then(pressure_level),
                processes: process_sample(),
                swap: swap(),
            }),
        }
    }
}

struct Host {
    port: libc::mach_port_t,
    page_size: u64,
    total_bytes: Option<u64>,
}

impl Host {
    fn new() -> Self {
        #[allow(deprecated)]
        let port = unsafe { libc::mach_host_self() };
        let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        Self {
            port,
            page_size: u64::try_from(page_size).unwrap_or_default(),
            total_bytes: None,
        }
    }

    fn cpu_ticks(&self) -> Option<Vec<CpuTicks>> {
        const STATES: usize = libc::CPU_STATE_MAX as usize;
        let mut processors = 0;
        let mut counters = ptr::null_mut();
        let mut count = 0;
        let result = unsafe {
            libc::host_processor_info(
                self.port,
                libc::PROCESSOR_CPU_LOAD_INFO,
                &mut processors,
                &mut counters,
                &mut count,
            )
        };
        if result != libc::KERN_SUCCESS || counters.is_null() {
            return None;
        }

        let len = count as usize;
        let ticks = (processors > 0 && len == processors as usize * STATES).then(|| {
            unsafe { slice::from_raw_parts(counters, len) }
                .as_chunks::<STATES>()
                .0
                .iter()
                .map(|core| CpuTicks {
                    busy: (core[libc::CPU_STATE_USER as usize] as u32)
                        .wrapping_add(core[libc::CPU_STATE_SYSTEM as usize] as u32)
                        .wrapping_add(core[libc::CPU_STATE_NICE as usize] as u32),
                    idle: core[libc::CPU_STATE_IDLE as usize] as u32,
                })
                .collect()
        });
        #[allow(deprecated)]
        unsafe {
            libc::vm_deallocate(
                libc::mach_task_self(),
                counters.addr(),
                len * size_of::<libc::integer_t>(),
            );
        }
        ticks
    }

    fn memory_pages(&mut self) -> Option<MemoryPages> {
        self.total_bytes = self.total_bytes.or_else(total_memory);
        let total_bytes = self.total_bytes?;
        if self.page_size == 0 {
            return None;
        }

        let mut count = libc::HOST_VM_INFO64_COUNT;
        let mut stats: libc::vm_statistics64 = unsafe { std::mem::zeroed() };
        let result = unsafe {
            libc::host_statistics64(
                self.port,
                libc::HOST_VM_INFO64,
                ptr::from_mut(&mut stats).cast(),
                &mut count,
            )
        };
        const MIN_WORDS: usize = (offset_of!(libc::vm_statistics64, internal_page_count)
            + size_of::<libc::natural_t>())
            / size_of::<libc::integer_t>();
        (result == libc::KERN_SUCCESS && count as usize >= MIN_WORDS).then_some(MemoryPages {
            internal: stats.internal_page_count,
            purgeable: stats.purgeable_count,
            external: stats.external_page_count,
            wired: stats.wire_count,
            compressed: stats.compressor_page_count,
            page_size: self.page_size,
            total_bytes,
        })
    }
}

fn process_sample() -> Option<ProcessSample> {
    let count = unsafe { libc::proc_listallpids(ptr::null_mut(), 0) };
    let count = usize::try_from(count).ok().filter(|&count| count > 0)?;
    let mut pids = vec![0; count + 64];
    let bytes = i32::try_from(pids.len() * size_of::<Pid>()).ok()?;
    let count = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), bytes) };
    let count = usize::try_from(count).ok().filter(|&count| count > 0)?;
    pids.truncate(count);

    #[allow(deprecated)]
    let time = unsafe { libc::mach_absolute_time() };
    let processes = pids
        .into_iter()
        .filter_map(|pid| Some((pid, process(pid)?)))
        .collect();
    Some(ProcessSample {
        time,
        processes,
        apps: regular_apps(),
    })
}

fn process(pid: Pid) -> Option<Process> {
    if pid <= 0 {
        return None;
    }
    let mut info = MaybeUninit::<libc::proc_taskallinfo>::uninit();
    let size = size_of::<libc::proc_taskallinfo>() as i32;
    let count = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTASKALLINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    if count != size {
        return None;
    }
    let info = unsafe { info.assume_init() };
    let parent = info.pbsd.pbi_ppid as Pid;
    Some(Process {
        parent,
        responsible: (parent == LAUNCHD).then(|| responsible(pid)).flatten(),
        started: (info.pbsd.pbi_start_tvsec, info.pbsd.pbi_start_tvusec),
        cpu_time: info
            .ptinfo
            .pti_total_user
            .saturating_add(info.ptinfo.pti_total_system),
        memory_bytes: footprint(pid).unwrap_or(0),
    })
}

const LAUNCHD: Pid = 1;

fn responsible(pid: Pid) -> Option<Pid> {
    type Lookup = unsafe extern "C" fn(Pid) -> Pid;
    static LOOKUP: OnceLock<Option<Lookup>> = OnceLock::new();
    let lookup = (*LOOKUP.get_or_init(|| {
        let symbol = unsafe {
            libc::dlsym(
                libc::RTLD_DEFAULT,
                c"responsibility_get_pid_responsible_for_pid".as_ptr(),
            )
        };
        (!symbol.is_null())
            .then(|| unsafe { std::mem::transmute::<*mut libc::c_void, Lookup>(symbol) })
    }))?;
    Some(unsafe { lookup(pid) }).filter(|&found| found > LAUNCHD)
}

fn footprint(pid: Pid) -> Option<u64> {
    let mut usage = MaybeUninit::<libc::rusage_info_v2>::uninit();
    let result =
        unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V2, usage.as_mut_ptr().cast()) };
    (result == 0).then(|| unsafe { usage.assume_init() }.ri_phys_footprint)
}

fn regular_apps() -> HashMap<Pid, String> {
    autoreleasepool(|_| {
        NSWorkspace::sharedWorkspace()
            .runningApplications()
            .iter()
            .filter(|app| {
                !app.isTerminated()
                    && app.activationPolicy() == NSApplicationActivationPolicy::Regular
            })
            .filter_map(|app| Some((app.processIdentifier(), app.localizedName()?.to_string())))
            .collect()
    })
}

fn swap() -> Option<Swap> {
    let mut usage = [0; 32];
    if sysctl(c"vm.swapusage", &mut usage)? < 24 {
        return None;
    }
    let field = |at: usize| Some(u64::from_ne_bytes(usage.get(at..at + 8)?.try_into().ok()?));
    Some(Swap {
        total_bytes: field(0)?,
        used_bytes: field(16)?,
    })
}

fn total_memory() -> Option<u64> {
    let mut bytes = [0; size_of::<u64>()];
    (sysctl(c"hw.memsize", &mut bytes)? == bytes.len())
        .then(|| u64::from_ne_bytes(bytes))
        .filter(|&bytes| bytes > 0)
}

struct Cores {
    counts: Vec<CoreCount>,
    fastest_first: Vec<usize>,
}

fn cores() -> Option<Cores> {
    let counts = core_counts()?;
    let fastest_first = fastest_first(&counts, &core_clusters())?;
    Some(Cores {
        counts,
        fastest_first,
    })
}

fn core_counts() -> Option<Vec<CoreCount>> {
    let levels = sysctl_u32(c"hw.nperflevels").filter(|&levels| levels > 0)?;
    let counts = (0..levels)
        .map(|level| {
            let name_key = CString::new(format!("hw.perflevel{level}.name")).ok()?;
            let count_key = CString::new(format!("hw.perflevel{level}.logicalcpu")).ok()?;
            let count = sysctl_u32(&count_key)?;
            let mut name = [0; 64];
            let len = sysctl(&name_key, &mut name)?;
            let kind = match CStr::from_bytes_with_nul(&name[..len]).ok()?.to_bytes() {
                b"Super" => CoreKind::Super,
                b"Performance" => CoreKind::Performance,
                b"Efficiency" => CoreKind::Efficiency,
                _ => return None,
            };
            Some(CoreCount { kind, count })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(counts.into_iter().filter(|level| level.count > 0).collect())
}

fn fastest_first(counts: &[CoreCount], clusters: &[(usize, u8)]) -> Option<Vec<usize>> {
    if let [only] = counts {
        return Some((0..only.count as usize).collect());
    }
    let groups = b"PME"
        .iter()
        .map(|letter| {
            let mut cores: Vec<_> = clusters
                .iter()
                .filter(|(_, cluster)| cluster == letter)
                .map(|&(core, _)| core)
                .collect();
            cores.sort_unstable();
            cores
        })
        .filter(|cores| !cores.is_empty())
        .collect::<Vec<_>>();
    let matches = groups.len() == counts.len()
        && groups
            .iter()
            .zip(counts)
            .all(|(cores, level)| cores.len() == level.count as usize);
    let order: Vec<_> = groups.into_iter().flatten().collect();
    let mut sorted = order.clone();
    sorted.sort_unstable();
    (matches && sorted.iter().copied().eq(0..clusters.len())).then_some(order)
}

fn arranged(ticks: &[CpuTicks], order: &[usize]) -> Vec<CpuTicks> {
    order
        .iter()
        .filter_map(|&core| ticks.get(core).copied())
        .collect()
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IORegistryEntryFromPath(main_port: u32, path: *const libc::c_char) -> u32;
    fn IORegistryEntryGetChildIterator(
        entry: u32,
        plane: *const libc::c_char,
        iterator: *mut u32,
    ) -> i32;
    fn IOIteratorNext(iterator: u32) -> u32;
    fn IORegistryEntryCreateCFProperty(
        entry: u32,
        key: CFStringRef,
        allocator: *const libc::c_void,
        options: u32,
    ) -> CFTypeRef;
    fn IOObjectRelease(object: u32) -> i32;
}

fn core_clusters() -> Vec<(usize, u8)> {
    let mut clusters = Vec::new();
    unsafe {
        let cpus = IORegistryEntryFromPath(0, c"IODeviceTree:/cpus".as_ptr());
        if cpus == 0 {
            return clusters;
        }
        let mut iterator = 0;
        let found = IORegistryEntryGetChildIterator(cpus, c"IODeviceTree".as_ptr(), &mut iterator);
        IOObjectRelease(cpus);
        if found != 0 {
            return clusters;
        }
        loop {
            let core = IOIteratorNext(iterator);
            if core == 0 {
                break;
            }
            let number = property(core, "logical-cpu-id")
                .and_then(|value| value.downcast::<CFNumber>())
                .and_then(|value| usize::try_from(value.to_i64()?).ok());
            let cluster = property(core, "cluster-type")
                .and_then(|value| value.downcast::<CFData>())
                .and_then(|value| value.bytes().first().copied());
            clusters.extend(number.zip(cluster));
            IOObjectRelease(core);
        }
        IOObjectRelease(iterator);
    }
    clusters
}

fn property(entry: u32, key: &str) -> Option<CFType> {
    let key = CFString::new(key);
    let value = unsafe {
        IORegistryEntryCreateCFProperty(entry, key.as_concrete_TypeRef(), ptr::null(), 0)
    };
    (!value.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(value) })
}

fn sysctl_u32(name: &CStr) -> Option<u32> {
    let mut value = [0; size_of::<u32>()];
    (sysctl(name, &mut value)? == value.len()).then(|| u32::from_ne_bytes(value))
}

fn sysctl(name: &CStr, output: &mut [u8]) -> Option<usize> {
    let mut len = output.len();
    let result = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            output.as_mut_ptr().cast(),
            &mut len,
            ptr::null_mut(),
            0,
        )
    };
    (result == 0 && len <= output.len()).then_some(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(kind: CoreKind, count: u32) -> CoreCount {
        CoreCount { kind, count }
    }

    fn busy(cores: &[u32]) -> Vec<CpuTicks> {
        cores
            .iter()
            .map(|&busy| CpuTicks { busy, idle: 0 })
            .collect()
    }

    #[test]
    fn each_core_load_lands_in_the_group_of_its_own_kind() {
        let counts = [
            count(CoreKind::Performance, 2),
            count(CoreKind::Efficiency, 4),
        ];
        let clusters = [
            (0, b'E'),
            (1, b'E'),
            (2, b'E'),
            (3, b'E'),
            (4, b'P'),
            (5, b'P'),
        ];
        let order = fastest_first(&counts, &clusters).unwrap();
        let loads = arranged(&busy(&[90, 91, 92, 93, 1, 2]), &order);
        assert_eq!(
            loads.iter().map(|core| core.busy).collect::<Vec<_>>(),
            [1, 2, 90, 91, 92, 93]
        );
    }

    #[test]
    fn super_cores_come_before_performance_cores() {
        let counts = [count(CoreKind::Super, 1), count(CoreKind::Performance, 2)];
        assert_eq!(
            fastest_first(&counts, &[(1, b'M'), (0, b'M'), (2, b'P')]),
            Some(vec![2, 0, 1])
        );
    }

    #[test]
    fn cores_stay_in_one_group_when_their_kinds_do_not_add_up() {
        let counts = [
            count(CoreKind::Performance, 2),
            count(CoreKind::Efficiency, 2),
        ];
        assert_eq!(fastest_first(&counts, &[]), None);
        assert_eq!(
            fastest_first(&counts, &[(0, b'E'), (1, b'P'), (2, b'P'), (3, b'P')]),
            None
        );
        assert_eq!(
            fastest_first(&counts, &[(0, b'E'), (0, b'E'), (2, b'P'), (3, b'P')]),
            None
        );
        assert_eq!(
            fastest_first(&[count(CoreKind::Performance, 3)], &[]),
            Some(vec![0, 1, 2])
        );
    }

    #[test]
    fn the_system_says_which_app_a_process_works_for() {
        assert!(responsible(std::process::id() as Pid).is_some());
    }
}
