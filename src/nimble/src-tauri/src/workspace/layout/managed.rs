use super::{CapturedAssignment, Rect};
use crate::{
    manager::{self, desk_config::live_name},
    tiling::{self, WindowHandle, tree::Mode},
};

fn explain(reason: String) -> String {
    manager::ownership_reason(&reason).map_or(reason.clone(), |text| format!("{text}."))
}

pub(super) fn capture(window: &WindowHandle) -> (CapturedAssignment, Option<Rect>) {
    let (assignment, logical) = manager::capture_bench_window(window);
    let assignment = match assignment {
        Ok((desk, order)) => CapturedAssignment::Managed { desk, order },
        Err(reason) => CapturedAssignment::Skipped { reason },
    };
    let logical = logical.map(|frame| Rect {
        x: frame.x,
        y: frame.y,
        width: frame.width,
        height: frame.height,
    });
    (assignment, logical)
}

pub(super) fn available() -> bool {
    manager::desks_unavailable().is_none()
}

pub(super) fn note(desk: Option<&str>) -> Option<String> {
    desk.map(|desk| {
        let reason = manager::desks_unavailable().unwrap_or("another Bench is running");
        format!("Workspace '{}' unchanged: {reason}.", live_name(desk))
    })
}

pub(super) fn send(pid: i32, window: &WindowHandle, desk: &str) -> Result<(), String> {
    manager::send_bench_window(pid, window, desk).map_err(explain)
}

pub(super) fn select(desk: &str) -> Result<(), String> {
    manager::select_bench_desk(desk).map_err(|reason| {
        format!(
            "Landing Workspace '{}' unchanged: {}",
            live_name(desk),
            explain(reason)
        )
    })
}

pub(super) fn set_layout(desk: &str, mode: Mode) -> Result<(), String> {
    manager::set_bench_layout(desk, mode).map_err(explain)
}

pub(super) fn order(desk: &str, windows: &[(i32, WindowHandle)]) -> Result<(), String> {
    manager::order_bench_windows(desk, windows).map_err(explain)
}

pub(super) fn place(
    pid: i32,
    window: &WindowHandle,
    rect: Rect,
    place: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let frame = tiling::Rect {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
    };
    manager::place_bench_frame(pid, window, frame, place).map_err(explain)
}
