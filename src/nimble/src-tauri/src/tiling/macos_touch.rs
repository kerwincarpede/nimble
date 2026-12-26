//! Reads trackpad touches on macOS for swipes. macOS has no public API for
//! system-wide swipes, so this loads MultitouchSupport at run time, as
//! SkyLight is, and listens only while `[tiling.pointer] swipes` is on.

use std::{
    ffi::{CStr, c_void},
    sync::{Mutex, Once, OnceLock},
    time::Duration,
};

use core_foundation::{
    array::{CFArray, CFArrayRef},
    base::{CFType, TCFType},
};

use super::pointer::{self, Live, ScrollPhase, SwipeScroll, Swipes};
use crate::runtime::action::Platform;

/// How often the listener follows the swipes switch.
const RECHECK: Duration = Duration::from_secs(1);

/// How far the fingers travel, as a share of the trackpad, for one step.
const STEP: f32 = 0.2;

/// A touch is on the trackpad from making contact until it breaks.
const MAKE_TOUCH: i32 = 3;
const BREAK_TOUCH: i32 = 5;

const UNAVAILABLE: &str = "macOS did not let Nimble read the trackpad.";

#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: f32,
    y: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Vector {
    position: Point,
    velocity: Point,
}

/// One contact in a MultitouchSupport frame.
#[repr(C)]
#[derive(Clone, Copy)]
struct Touch {
    frame: i32,
    timestamp: f64,
    identifier: i32,
    state: i32,
    finger: i32,
    hand: i32,
    normalized: Vector,
    size: f32,
    zero: i32,
    angle: f32,
    major_axis: f32,
    minor_axis: f32,
    absolute: Vector,
    reserved: [i32; 2],
    density: f32,
}

type Device = *mut c_void;
type Callback = unsafe extern "C" fn(Device, *const Touch, i32, f64, i32) -> i32;

struct Calls {
    devices: unsafe extern "C" fn() -> CFArrayRef,
    register: unsafe extern "C" fn(Device, Callback),
    unregister: unsafe extern "C" fn(Device, Callback),
    start: unsafe extern "C" fn(Device, i32),
    stop: unsafe extern "C" fn(Device),
    service: Option<unsafe extern "C" fn(Device) -> u32>,
}

fn calls() -> Option<&'static Calls> {
    static CALLS: OnceLock<Option<Calls>> = OnceLock::new();
    CALLS
        .get_or_init(|| {
            let path =
                c"/System/Library/PrivateFrameworks/MultitouchSupport.framework/MultitouchSupport";
            let library =
                unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL) };
            if library.is_null() {
                return None;
            }
            let find = |name: &CStr| {
                let found = unsafe { libc::dlsym(library, name.as_ptr()) };
                (!found.is_null()).then_some(found)
            };
            unsafe {
                Some(Calls {
                    devices: std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> CFArrayRef>(
                        find(c"MTDeviceCreateList")?,
                    ),
                    register: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Device, Callback)>(
                        find(c"MTRegisterContactFrameCallback")?,
                    ),
                    unregister: std::mem::transmute::<
                        *mut c_void,
                        unsafe extern "C" fn(Device, Callback),
                    >(find(c"MTUnregisterContactFrameCallback")?),
                    start: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Device, i32)>(
                        find(c"MTDeviceStart")?,
                    ),
                    stop: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Device)>(find(
                        c"MTDeviceStop",
                    )?),
                    service: find(c"MTDeviceGetService").map(|found| {
                        std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Device) -> u32>(
                            found,
                        )
                    }),
                })
            }
        })
        .as_ref()
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceButtonState(state: i32, button: u32) -> bool;
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IORegistryEntryGetRegistryEntryID(entry: u32, id: *mut u64) -> i32;
}

/// The combined session's button state: a click on the trackpad itself.
const COMBINED_SESSION: i32 = 0;

fn button_down() -> bool {
    (0..3).any(|button| unsafe { CGEventSourceButtonState(COMBINED_SESSION, button) })
}

static SWIPES: Mutex<Option<Swipes>> = Mutex::new(None);

static SCROLL: Mutex<SwipeScroll> = Mutex::new(SwipeScroll::Idle);

fn scroll() -> std::sync::MutexGuard<'static, SwipeScroll> {
    SCROLL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(crate) fn swallows_scroll(phase: ScrollPhase) -> bool {
    let mut scroll = scroll();
    let (next, swallowed) = scroll.scrolled(phase);
    *scroll = next;
    swallowed
}

/// The fingers on the trackpad and their middle, in steps with y growing
/// downward. MultitouchSupport counts y up from the bottom edge.
fn middle(touches: &[Touch]) -> (usize, (f64, f64)) {
    let mut count = 0_usize;
    let (mut x, mut y) = (0.0_f32, 0.0_f32);
    for touch in touches
        .iter()
        .filter(|touch| (MAKE_TOUCH..=BREAK_TOUCH).contains(&touch.state))
    {
        count += 1;
        x += touch.normalized.position.x;
        y += 1.0 - touch.normalized.position.y;
    }
    if count == 0 {
        return (0, (0.0, 0.0));
    }
    let share = count as f32 * STEP;
    (count, (f64::from(x / share), f64::from(y / share)))
}

unsafe extern "C" fn frame(_: Device, touches: *const Touch, count: i32, _: f64, _: i32) -> i32 {
    let touches = match usize::try_from(count) {
        Ok(count) if count > 0 && !touches.is_null() => unsafe {
            std::slice::from_raw_parts(touches, count)
        },
        _ => &[],
    };
    let (fingers, at) = middle(touches);
    let Ok(mut swipes) = SWIPES.try_lock() else {
        return 0;
    };
    let Some(swipes) = swipes.as_mut() else {
        return 0;
    };
    // Fewer than three contacts cost only the count above.
    let button = fingers >= 3 && button_down();
    let runner = Live(Platform::Macos);
    swipes.frame(&runner, fingers, at, button);
    let before = *scroll();
    let after = before.touched(fingers, || swipes.bound(&runner));
    if after != before {
        *scroll() = after;
    }
    0
}

fn connected(calls: &Calls) -> Option<CFArray<CFType>> {
    let list = unsafe { (calls.devices)() };
    if list.is_null() {
        return None;
    }
    let devices = unsafe { CFArray::<CFType>::wrap_under_create_rule(list) };
    (!devices.is_empty()).then_some(devices)
}

fn connections(calls: &Calls, devices: &CFArray<CFType>) -> Vec<u64> {
    let mut found: Vec<u64> = devices
        .iter()
        .map(|device| {
            let mut id = 0;
            if let Some(service) = calls.service {
                unsafe {
                    let service = service(device.as_CFTypeRef().cast_mut());
                    IORegistryEntryGetRegistryEntryID(service, &raw mut id);
                }
            }
            id
        })
        .collect();
    found.sort_unstable();
    found
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Start,
    Restart,
    Stop,
    Keep,
}

fn step(listening: Option<&[u64]>, wanted: bool, connections: impl FnOnce() -> Vec<u64>) -> Step {
    match (listening, wanted) {
        (None, true) => Step::Start,
        (Some(_), false) => Step::Stop,
        (Some(heard), true) if heard != connections() => Step::Restart,
        _ => Step::Keep,
    }
}

fn refusal(calls: Option<&Calls>) -> Option<&'static str> {
    calls.is_none().then_some(UNAVAILABLE)
}

struct Listening {
    devices: CFArray<CFType>,
    connections: Vec<u64>,
}

impl Listening {
    fn start(calls: &Calls) -> Option<Self> {
        let devices = connected(calls)?;
        *SWIPES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Swipes::default());
        for device in devices.iter() {
            let device = device.as_CFTypeRef().cast_mut();
            unsafe {
                (calls.register)(device, frame);
                (calls.start)(device, 0);
            }
        }
        let connections = connections(calls, &devices);
        Some(Self {
            devices,
            connections,
        })
    }

    fn stop(self, calls: &Calls) {
        for device in self.devices.iter() {
            let device = device.as_CFTypeRef().cast_mut();
            unsafe {
                (calls.unregister)(device, frame);
                (calls.stop)(device);
            }
        }
        *SWIPES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        *scroll() = SwipeScroll::Idle;
    }
}

pub(crate) fn start() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("nimble-swipes".into())
            .spawn(follow);
    });
}

/// Listens to the trackpads while swipes are on, and stops when they go
/// off, so no touch is read otherwise.
fn follow() {
    let mut listening: Option<Listening> = None;
    let mut off = 0_u8;
    loop {
        // A busy manager reads as off once; stop only when it says so twice.
        off = if pointer::swipes_on() {
            0
        } else {
            off.saturating_add(1)
        };
        let wanted = off < 2 && (listening.is_some() || off == 0);
        let next = step(
            listening.as_ref().map(|open| open.connections.as_slice()),
            wanted,
            || {
                calls()
                    .and_then(|calls| Some(connections(calls, &connected(calls)?)))
                    .unwrap_or_default()
            },
        );
        if matches!(next, Step::Stop | Step::Restart)
            && let (Some(open), Some(calls)) = (listening.take(), calls())
        {
            open.stop(calls);
        }
        match next {
            Step::Start | Step::Restart => {
                listening = calls().and_then(Listening::start);
                pointer::set_swipes_unavailable(refusal(calls()));
            }
            Step::Stop => pointer::set_swipes_unavailable(None),
            Step::Keep => {}
        }
        std::thread::sleep(RECHECK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(state: i32, x: f32, y: f32) -> Touch {
        let point = Point { x, y };
        let still = Point { x: 0.0, y: 0.0 };
        Touch {
            frame: 0,
            timestamp: 0.0,
            identifier: 0,
            state,
            finger: 0,
            hand: 0,
            normalized: Vector {
                position: point,
                velocity: still,
            },
            size: 0.0,
            zero: 0,
            angle: 0.0,
            major_axis: 0.0,
            minor_axis: 0.0,
            absolute: Vector {
                position: still,
                velocity: still,
            },
            reserved: [0; 2],
            density: 0.0,
        }
    }

    #[test]
    fn a_trackpad_that_connects_or_reconnects_is_listened_to() {
        let step = |listening: Option<&[u64]>, wanted, connections: &[u64]| {
            step(listening, wanted, || connections.to_vec())
        };
        assert_eq!(step(None, true, &[1]), Step::Start);
        assert_eq!(step(Some(&[1]), true, &[1]), Step::Keep);
        assert_eq!(step(Some(&[1]), true, &[1, 2]), Step::Restart);
        assert_eq!(step(Some(&[1, 2]), true, &[1, 3]), Step::Restart);
        assert_eq!(step(Some(&[1, 2]), true, &[]), Step::Restart);
        assert_eq!(step(Some(&[1]), false, &[1, 2]), Step::Stop);
        assert_eq!(step(None, false, &[1]), Step::Keep);
    }

    #[test]
    fn a_trackpad_that_is_away_is_not_a_refusal() {
        assert_eq!(refusal(None), Some(UNAVAILABLE));
        assert_eq!(refusal(calls()), None);
    }

    #[test]
    fn a_frame_counts_the_fingers_touching_and_their_middle_in_steps() {
        assert_eq!(size_of::<Touch>(), 96);
        let (fingers, (x, y)) = middle(&[
            touch(4, 0.2, 0.8),
            touch(4, 0.4, 0.8),
            touch(3, 0.6, 0.8),
            touch(7, 0.9, 0.1),
        ]);
        assert_eq!(fingers, 3);
        assert!((x - 2.0).abs() < 1e-4, "{x}");
        assert!((y - 1.0).abs() < 1e-4, "{y}");
        assert_eq!(middle(&[]).0, 0);
    }
}
