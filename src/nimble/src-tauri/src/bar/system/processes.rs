use std::cmp::Reverse;
use std::collections::HashMap;

use super::{BusyApp, MemoryApp};

pub(super) type Pid = i32;

#[cfg(any(test, target_os = "macos"))]
pub(super) struct Process {
    pub parent: Pid,
    pub responsible: Option<Pid>,
    pub started: (u64, u64),
    pub cpu_time: u64,
    pub memory_bytes: u64,
}

#[cfg(any(test, target_os = "macos"))]
pub(super) struct ProcessSample {
    pub time: u64,
    pub processes: HashMap<Pid, Process>,
    pub apps: HashMap<Pid, String>,
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) struct NamedProcess {
    pub group_key: String,
    pub display_name: String,
    pub started: u64,
    pub cpu_time: u64,
    pub memory_bytes: u64,
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) struct NamedProcessSample {
    pub time: u64,
    pub processes: HashMap<Pid, NamedProcess>,
}

pub(super) enum ProcessSnapshot {
    #[cfg(any(test, target_os = "macos"))]
    Tree(ProcessSample),
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Grouped(NamedProcessSample),
}

impl ProcessSnapshot {
    pub(super) fn busiest(&self, before: &Self, cores: usize) -> Option<Vec<BusyApp>> {
        match (self, before) {
            #[cfg(any(test, target_os = "macos"))]
            (Self::Tree(after), Self::Tree(before)) => after.busiest(before, cores),
            (Self::Grouped(after), Self::Grouped(before)) => after.busiest(before, cores),
            #[cfg(any(test, target_os = "macos"))]
            _ => None,
        }
    }

    pub(super) fn largest(&self) -> Vec<MemoryApp> {
        match self {
            #[cfg(any(test, target_os = "macos"))]
            Self::Tree(sample) => sample.largest(),
            Self::Grouped(sample) => sample.largest(),
        }
    }
}

const TOP_APPS: usize = 10;

#[cfg(any(test, target_os = "macos"))]
impl ProcessSample {
    pub(super) fn busiest(&self, before: &Self, cores: usize) -> Option<Vec<BusyApp>> {
        let capacity = u128::from(self.time.checked_sub(before.time)?) * cores as u128;
        if capacity == 0 {
            return None;
        }

        let mut app_times = HashMap::<Pid, u128>::new();
        let mut cache = HashMap::<Pid, Option<Pid>>::with_capacity(self.processes.len());
        let mut path = Vec::new();
        for (&pid, process) in &self.processes {
            let delta = before
                .processes
                .get(&pid)
                .filter(|old| old.started == process.started)
                .and_then(|old| process.cpu_time.checked_sub(old.cpu_time));
            if let Some(delta) = delta
                && let Some(app) = self.app_for_cached(pid, &mut cache, &mut path)
            {
                *app_times.entry(app).or_default() += u128::from(delta);
            }
        }
        let mut ranked: Vec<_> = app_times.into_iter().collect();
        ranked.sort_unstable_by_key(|&(pid, time)| (Reverse(time), pid));
        Some(
            ranked
                .into_iter()
                .take(TOP_APPS)
                .map(|(pid, time)| BusyApp {
                    pid,
                    name: self.apps[&pid].clone(),
                    cpu_tenths: ((1000 * time.min(capacity) + capacity / 2) / capacity) as u16,
                })
                .collect(),
        )
    }

    pub(super) fn largest(&self) -> Vec<MemoryApp> {
        let mut app_bytes = HashMap::<Pid, u64>::new();
        let mut cache = HashMap::<Pid, Option<Pid>>::with_capacity(self.processes.len());
        let mut path = Vec::new();
        for (&pid, process) in &self.processes {
            if let Some(app) = self.app_for_cached(pid, &mut cache, &mut path) {
                let total = app_bytes.entry(app).or_default();
                *total = total.saturating_add(process.memory_bytes);
            }
        }
        let mut ranked: Vec<_> = app_bytes
            .into_iter()
            .filter(|&(_, bytes)| bytes > 0)
            .collect();
        ranked.sort_unstable_by_key(|&(pid, bytes)| (Reverse(bytes), pid));
        ranked
            .into_iter()
            .take(TOP_APPS)
            .map(|(pid, bytes)| MemoryApp {
                pid,
                name: self.apps[&pid].clone(),
                bytes,
            })
            .collect()
    }

    fn app_for_cached(
        &self,
        start: Pid,
        cache: &mut HashMap<Pid, Option<Pid>>,
        path: &mut Vec<Pid>,
    ) -> Option<Pid> {
        if let Some(&known) = cache.get(&start) {
            return known;
        }
        path.clear();
        let mut pid = start;
        let resolved = loop {
            if let Some(&known) = cache.get(&pid) {
                break known;
            }
            if self.apps.contains_key(&pid) {
                break Some(pid);
            }
            if path.contains(&pid) {
                break None;
            }
            path.push(pid);
            let Some(process) = self.processes.get(&pid) else {
                break None;
            };
            let next = process.responsible.unwrap_or(process.parent);
            if next <= 0 {
                break None;
            }
            pid = next;
        };
        for &seen in path.iter() {
            cache.insert(seen, resolved);
        }
        cache.insert(start, resolved);
        resolved
    }
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
impl NamedProcessSample {
    pub(super) fn busiest(&self, before: &Self, cores: usize) -> Option<Vec<BusyApp>> {
        let capacity = u128::from(self.time.checked_sub(before.time)?) * cores as u128;
        if capacity == 0 {
            return None;
        }

        let mut groups = HashMap::<&str, (u128, Pid, &str)>::new();
        for (&pid, process) in &self.processes {
            let delta = before
                .processes
                .get(&pid)
                .filter(|old| old.started == process.started)
                .and_then(|old| process.cpu_time.checked_sub(old.cpu_time));
            if let Some(delta) = delta
                && delta > 0
                && !process.display_name.is_empty()
            {
                groups
                    .entry(process.group_key.as_str())
                    .and_modify(|(total, rep_pid, rep_name)| {
                        *total += u128::from(delta);
                        if pid < *rep_pid {
                            *rep_pid = pid;
                            *rep_name = process.display_name.as_str();
                        }
                    })
                    .or_insert((u128::from(delta), pid, process.display_name.as_str()));
            }
        }
        let mut ranked: Vec<_> = groups.into_values().collect();
        ranked.sort_unstable_by_key(|&(time, pid, _)| (Reverse(time), pid));
        Some(
            ranked
                .into_iter()
                .take(TOP_APPS)
                .map(|(time, pid, name)| BusyApp {
                    pid,
                    name: name.to_owned(),
                    cpu_tenths: ((1000 * time.min(capacity) + capacity / 2) / capacity) as u16,
                })
                .collect(),
        )
    }

    pub(super) fn largest(&self) -> Vec<MemoryApp> {
        let mut groups = HashMap::<&str, (u64, Pid, &str)>::new();
        for (&pid, process) in &self.processes {
            if process.memory_bytes > 0 && !process.display_name.is_empty() {
                groups
                    .entry(process.group_key.as_str())
                    .and_modify(|(total, rep_pid, rep_name)| {
                        *total = total.saturating_add(process.memory_bytes);
                        if pid < *rep_pid {
                            *rep_pid = pid;
                            *rep_name = process.display_name.as_str();
                        }
                    })
                    .or_insert((process.memory_bytes, pid, process.display_name.as_str()));
            }
        }
        let mut ranked: Vec<_> = groups.into_values().collect();
        ranked.sort_unstable_by_key(|&(bytes, pid, _)| (Reverse(bytes), pid));
        ranked
            .into_iter()
            .take(TOP_APPS)
            .map(|(bytes, pid, name)| MemoryApp {
                pid,
                name: name.to_owned(),
                bytes,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(parent: Pid, cpu_time: u64) -> Process {
        Process {
            parent,
            responsible: None,
            started: (1, 0),
            cpu_time,
            memory_bytes: 0,
        }
    }

    #[test]
    fn ranks_regular_apps_with_their_nearest_helpers_on_the_whole_mac_scale() {
        let apps = [(1, "Editor"), (4, "Browser"), (6, "Terminal"), (7, "Mail")];
        let mut after = ProcessSample {
            time: 1100,
            apps: apps.map(|(pid, name)| (pid, name.to_owned())).into(),
            processes: [
                (1, process(0, 300)),
                (2, process(1, 450)),
                (3, process(2, 450)),
                (4, process(1, 500)),
                (5, process(4, 600)),
                (6, process(0, 400)),
                (7, process(0, 200)),
                (8, process(99, 1000)),
                (9, process(10, 1000)),
                (10, process(9, 1000)),
                (11, process(7, 1000)),
                (12, process(7, 1000)),
            ]
            .into(),
        };
        let before = ProcessSample {
            time: 100,
            apps: HashMap::new(),
            processes: after
                .processes
                .iter()
                .map(|(&pid, process)| {
                    (
                        pid,
                        Process {
                            cpu_time: 100,
                            ..*process
                        },
                    )
                })
                .filter(|&(pid, _)| pid != 12)
                .collect(),
        };
        after.processes.get_mut(&11).unwrap().started = (2, 0);

        let result = after.busiest(&before, 10).unwrap();
        assert_eq!(
            result
                .iter()
                .map(|app| (app.name.as_str(), app.cpu_tenths))
                .take(3)
                .collect::<Vec<_>>(),
            [("Editor", 90), ("Browser", 90), ("Terminal", 30)]
        );
        assert!(result.len() <= TOP_APPS);
        assert!(after.busiest(&before, 0).is_none());
    }

    #[test]
    fn counts_helpers_the_system_started_with_the_app_they_work_for() {
        let helper = |responsible, memory_bytes| Process {
            responsible: Some(responsible),
            memory_bytes,
            ..process(1, 0)
        };
        let sample = |time, tab_time| ProcessSample {
            time,
            processes: [
                (
                    20,
                    Process {
                        memory_bytes: 200,
                        ..process(1, 0)
                    },
                ),
                (
                    21,
                    Process {
                        cpu_time: tab_time,
                        ..helper(20, 4000)
                    },
                ),
                (22, helper(22, 900)),
                (23, helper(24, 900)),
                (24, helper(23, 900)),
            ]
            .into(),
            apps: [(20, "Safari".into())].into(),
        };
        let after = sample(1100, 500);
        assert_eq!(
            after.largest(),
            [MemoryApp {
                pid: 20,
                name: "Safari".into(),
                bytes: 4200
            }]
        );
        assert_eq!(
            after.busiest(&sample(100, 0), 1),
            Some(vec![BusyApp {
                pid: 20,
                name: "Safari".into(),
                cpu_tenths: 500
            }])
        );
    }

    #[test]
    fn guards_missing_intervals_and_ignores_decreasing_counters() {
        let before = ProcessSample {
            time: 10,
            processes: [(1, process(0, 200))].into(),
            apps: HashMap::new(),
        };
        let mut after = ProcessSample {
            time: 10,
            processes: [(1, process(0, 100))].into(),
            apps: [(1, "Editor".into())].into(),
        };
        assert_eq!(after.busiest(&before, 10), None);
        after.time = 20;
        assert_eq!(after.busiest(&before, 10), Some(Vec::new()));
    }

    #[test]
    fn ranks_apps_by_memory_with_their_helpers() {
        let memory = |parent, memory_bytes| Process {
            memory_bytes,
            ..process(parent, 0)
        };
        let sample = ProcessSample {
            time: 0,
            processes: [
                (1, memory(0, 300)),
                (2, memory(1, 400)),
                (3, memory(0, 500)),
                (4, memory(0, 900)),
                (5, memory(0, 100)),
                (6, memory(0, 0)),
            ]
            .into(),
            apps: [
                (1, "Browser".into()),
                (3, "Editor".into()),
                (5, "Mail".into()),
                (6, "Idle".into()),
            ]
            .into(),
        };
        assert_eq!(
            sample.largest(),
            [
                MemoryApp {
                    pid: 1,
                    name: "Browser".into(),
                    bytes: 700
                },
                MemoryApp {
                    pid: 3,
                    name: "Editor".into(),
                    bytes: 500
                },
                MemoryApp {
                    pid: 5,
                    name: "Mail".into(),
                    bytes: 100
                },
            ]
        );
    }

    fn named(name: &str, started: u64, cpu_time: u64, memory_bytes: u64) -> NamedProcess {
        NamedProcess {
            group_key: name.to_ascii_lowercase(),
            display_name: name.to_owned(),
            started,
            cpu_time,
            memory_bytes,
        }
    }

    #[test]
    fn groups_named_processes_for_cpu_and_ignores_pid_reuse_and_idle() {
        let before = NamedProcessSample {
            time: 100,
            processes: [
                (10, named("Code", 1, 100, 100)),
                (20, named("code", 1, 200, 100)),
                (30, named("firefox", 1, 100, 100)),
                (40, named("reused", 1, 100, 100)),
                (50, named("idle", 1, 100, 100)),
                (60, named("vanished", 1, 100, 100)),
            ]
            .into(),
        };
        let after = NamedProcessSample {
            time: 1100,
            processes: [
                (10, named("Code", 1, 400, 300)),
                (20, named("code", 1, 800, 400)),
                (30, named("firefox", 1, 500, 900)),
                (40, named("reused", 2, 900, 200)),
                (50, named("idle", 1, 100, 100)),
                (70, named("newproc", 5, 900, 200)),
            ]
            .into(),
        };

        let busiest = after.busiest(&before, 10).unwrap();
        assert_eq!(
            busiest,
            [
                BusyApp {
                    pid: 10,
                    name: "Code".into(),
                    cpu_tenths: 90,
                },
                BusyApp {
                    pid: 30,
                    name: "firefox".into(),
                    cpu_tenths: 40,
                },
            ]
        );
        assert!(after.busiest(&before, 0).is_none());
        assert!(before.busiest(&after, 10).is_none());
    }

    #[test]
    fn groups_named_processes_by_memory_and_caps_at_top_ten() {
        let mut processes = HashMap::new();
        processes.insert(2, named("Browser", 1, 0, 300));
        processes.insert(5, named("browser", 1, 0, 500));
        processes.insert(9, named("Zero", 1, 0, 0));
        for index in 0..12 {
            processes.insert(
                100 + index,
                named(&format!("App{index}"), 1, 0, (index as u64 + 1) * 10),
            );
        }
        let sample = NamedProcessSample { time: 0, processes };
        let largest = sample.largest();
        assert_eq!(largest.len(), TOP_APPS);
        assert_eq!(
            largest[0],
            MemoryApp {
                pid: 2,
                name: "Browser".into(),
                bytes: 800,
            }
        );
        assert_eq!(largest[1].name, "App11");
        assert!(largest.iter().all(|app| app.name != "Zero"));
    }
}
