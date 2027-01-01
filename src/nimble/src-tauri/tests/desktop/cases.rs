#[cfg(any(target_os = "linux", target_os = "windows"))]
use std::path::PathBuf;
use std::time::Duration;
#[cfg(target_os = "linux")]
use std::time::Instant;

use serde_json::{Value, json};
#[cfg(target_os = "linux")]
use x11rb::protocol::xproto::ModMask;

#[cfg(target_os = "linux")]
use crate::watcher::ClipboardManager;
#[cfg(target_os = "linux")]
use crate::{
    login_start::MAIN_WINDOW,
    session::TEAMS_WINDOW,
    system::{AppWindow, Edge, KeyboardLayout, Process},
};
use crate::{
    scrolling::{self, Strip},
    session::{
        BENCH, Frame, HELD_CUT_KEY, HIGHLIGHT_WIDTH, LAUNCHED_WINDOW, LEADER_KEY, LOGIN_ARG,
        Nimble, OTHER_WINDOW, SNIPPET, SNIPPET_HERE, SavedBench, TestWindows, add_snippet,
        offers_the_front_app_s_snippets, settled, title, wait_until, wait_within,
    },
    system::System,
};

type Case = fn() -> Result<(), String>;

pub const CASES: &[(&str, Case)] = &[
    ("bench capture", bench_capture),
    ("minimised windows are skipped", minimised_windows),
    ("bench placement and focus", bench_placement),
    #[cfg(target_os = "windows")]
    (
        "a Bench places a maximised window",
        bench_places_a_maximised_window,
    ),
    ("focus highlight", focus_highlight),
    ("tap leader runs a bench", tap_leader),
    (
        "Leader Cut focuses, minimises and restores app windows",
        leader_app_windows,
    ),
    (
        "held Leader Cut launches an app when it has no window",
        leader_app_launch,
    ),
    (
        "Leader Cut follows an app to its virtual desktop",
        leader_app_desktop,
    ),
    #[cfg(target_os = "windows")]
    (
        "Leader Cut opens an app with arguments",
        leader_app_arguments,
    ),
    #[cfg(target_os = "linux")]
    (
        "a snippet replaces the selected text",
        snippet_over_selected_text,
    ),
    #[cfg(target_os = "linux")]
    (
        "leader keys and Hyper keep the second keyboard layout",
        leader_second_layout,
    ),
    (
        "leader keys keep the text field focused",
        leader_keys_keep_focus,
    ),
    (
        "a leader still held after its menu runs cut after cut",
        held_leader_runs_cuts,
    ),
    (
        "a snippet is pasted at the cursor and the clipboard restored",
        snippet_paste,
    ),
    (
        "one key pastes its snippet and the front app's snippets are offered",
        snippet_key,
    ),
    #[cfg(target_os = "linux")]
    (
        "a snippet from a Hyper chord waits until the Hyper key is let go",
        snippet_hyper,
    ),
    #[cfg(target_os = "linux")]
    (
        "a clipboard manager's read of a snippet is not taken for the paste",
        snippet_beside_a_clipboard_manager,
    ),
    (
        "a snippet that is not there yet opens Nimble's closed window to write it",
        snippet_new,
    ),
    (
        "leader clicks keep focus and click-away reaches the text field",
        leader_clicks_keep_focus,
    ),
    (
        "leader dismissal releases the keyboard",
        leader_dismissal_releases_keyboard,
    ),
    #[cfg(target_os = "linux")]
    (
        "leader shortcut held down opens once without focus",
        leader_held_shortcut,
    ),
    #[cfg(target_os = "linux")]
    (
        "leader shortcut answers to the key it was recorded on: German",
        || leader_recorded_shortcut("de", "KeyY", 29),
    ),
    #[cfg(target_os = "linux")]
    (
        "leader shortcut answers to the key it was recorded on: German second",
        || leader_recorded_shortcut("us,de", "KeyZ", 52),
    ),
    #[cfg(target_os = "linux")]
    (
        "leader desktop shortcuts leave no key down",
        leader_desktop_shortcuts,
    ),
    #[cfg(target_os = "linux")]
    (
        "leader idle timeout releases the X11 keyboard",
        leader_idle_limit,
    ),
    #[cfg(target_os = "windows")]
    (
        "leader shortcut held down does not choose from its menu",
        leader_held_shortcut,
    ),
    #[cfg(target_os = "linux")]
    (
        "leaders work beside a held key another app uses",
        leaders_beside_taken_key,
    ),
    #[cfg(target_os = "linux")]
    (
        "a leader changes between tap and shortcut beside a refused one",
        leader_changes_mode_beside_refused,
    ),
    #[cfg(target_os = "linux")]
    (
        "refused leader keys come back when another app lets go",
        refused_leaders_come_back,
    ),
    #[cfg(target_os = "windows")]
    (
        "leaders work beside a shortcut another app uses",
        leader_beside_taken_shortcut,
    ),
    #[cfg(target_os = "windows")]
    (
        "leader session lock releases the Windows keyboard",
        leader_session_lock,
    ),
    (
        "leader menu takes focus without native capture",
        leader_focused_fallback,
    ),
    (
        "leader brings a launched app to the front",
        leader_launches_app,
    ),
    (
        "leader brings an app's new window to the front",
        leader_opens_new_window,
    ),
    (
        "leader switches to a bench over another app",
        leader_switches_bench,
    ),
    (
        "leader reports a bench that cannot start",
        leader_reports_failed_bench,
    ),
    #[cfg(target_os = "windows")]
    (
        "leader brings an opened folder to the front",
        leader_opens_folder,
    ),
    #[cfg(target_os = "windows")]
    ("terminal commands", terminal_commands),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    ("Workspace layouts", workspace_layouts),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "three windows land in their Split tiles",
        split_three_windows,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "four windows land in the main area and the stack",
        main_and_stack_four_windows,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "the pointer follows a window focused by a key",
        pointer_follows_focus,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "focus follows the pointer into another window",
        focus_follows_pointer,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "Close window closes the window in front and no other",
        close_window_in_front,
    ),
    #[cfg(target_os = "windows")]
    (
        "a focus key gives the keyboard to the dialog a window waits on",
        focus_reaches_a_dialog,
    ),
    #[cfg(target_os = "windows")]
    (
        "the pointer over a dialog leaves the window behind it alone",
        pointer_over_a_dialog,
    ),
    #[cfg(target_os = "windows")]
    (
        "the highlight glides between windows on the GPU",
        highlight_glides,
    ),
    #[cfg(target_os = "windows")]
    (
        "the taskbar stays in front of a highlighted window",
        taskbar_stays_in_front,
    ),
    #[cfg(target_os = "windows")]
    (
        "the highlight hides while a window is dragged and returns after",
        highlight_hides_while_moving,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "a fixed-size window opens without being tiled",
        fixed_size_window,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "a title rule floats only the window it names",
        title_rule_window,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "a move-key resize past an app's size limits holds the far edges",
        resize_past_the_size_limits,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "Scrolling keeps four windows in their places",
        scrolling_four_windows,
    ),
    #[cfg(target_os = "linux")]
    (
        "Scrolling keeps a window that opens without focus behind",
        scrolling_unfocused_window,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "Workspace switching leaves your minimised windows alone",
        workspace_switching,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "restoring a hidden window shows its Workspace",
        workspace_restored_window,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "restoring a window you minimised shows its Workspace",
        workspace_restored_minimised_window,
    ),
    #[cfg(target_os = "linux")]
    (
        "going back to a virtual desktop shows the Workspace of the window in focus",
        workspace_after_another_desktop,
    ),
    #[cfg(target_os = "linux")]
    (
        "window keys start from the last window after you click the desktop",
        crate::drag_cases::keys_after_a_desktop_click,
    ),
    #[cfg(target_os = "windows")]
    (
        "window keys work with Nimble in front and after an empty Workspace",
        crate::drag_cases::keys_without_a_managed_window,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    ("a killed Nimble gets every window back", workspace_recovery),
    (
        "a window minimised before a restart stays minimised",
        minimised_before_a_restart,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "a login start stays quiet, even after an update that was not installed",
        login_start_stays_quiet,
    ),
    #[cfg(target_os = "windows")]
    ("a tray icon that Windows lost comes back", lost_tray_icon),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "an update after a login start keeps managing windows",
        update_after_login_start,
    ),
    #[cfg(target_os = "linux")]
    ("a login start without a tray shows the main window", || {
        crate::login_start::without_a_tray(|| System::open()?.shown(MAIN_WINDOW))
    }),
    #[cfg(target_os = "linux")]
    (
        "a login start stays in a tray that starts after Nimble",
        || crate::login_start::tray_after_nimble(|| System::open()?.shown(MAIN_WINDOW)),
    ),
    #[cfg(target_os = "linux")]
    (
        "a login start keeps a window closed that was closed without a tray",
        crate::login_start::opened_and_closed_while_waiting,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "Bench fills two Workspaces and lands in one",
        bench_two_workspaces,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "Bench waits for a window that is still resizing",
        bench_resizing_window,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "Bench sends a late window to its Workspace",
        bench_late_window,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "Leader Cut jumps to the Workspace holding the app",
        leader_app_workspace,
    ),
    #[cfg(target_os = "linux")]
    (
        "A Workspace switch waits for a slow window manager",
        slow_window_manager,
    ),
    #[cfg(target_os = "linux")]
    (
        "A window manager that stops for a while doesn't leave a Workspace empty",
        stuck_window_manager,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "Opens on follows a renamed Workspace",
        leader_opens_on_workspace,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "Opens on leaves a running app in its Workspace",
        leader_opens_on_running_app,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "Workspace bar says when a shortcut changes the layout",
        layout_notice_after_shortcut,
    ),
    #[cfg(target_os = "windows")]
    ("Workspace bar gallery in light", bar_gallery_light),
    #[cfg(target_os = "windows")]
    ("Workspace bar gallery in dark", bar_gallery_dark),
    #[cfg(target_os = "windows")]
    (
        "Workspace bar shows the Overview and keeps tiles still for fullscreen",
        bar_with_managed_workspaces,
    ),
    #[cfg(target_os = "windows")]
    (
        "a quick click on the hovered Clock takes the keyboard over the main window",
        quick_clock_click_over_main_window,
    ),
    #[cfg(target_os = "windows")]
    (
        "a quick click on the hovered Clock takes the keyboard over a console",
        quick_clock_click_over_console,
    ),
    #[cfg(target_os = "windows")]
    (
        "closing the Workspace bar from its panel closes only the panel",
        bar_stays_after_a_close_request,
    ),
    #[cfg(target_os = "windows")]
    (
        "Workspace bar keeps focus, reserves its space, hides for fullscreen and leaves no space after a crash",
        bar_reserves_space,
    ),
    #[cfg(target_os = "windows")]
    ("Workspace bar opens its CPU panel", || {
        bar_opens_panel("cpu")
    }),
    #[cfg(target_os = "windows")]
    ("Workspace bar opens its Memory panel", || {
        bar_opens_panel("memory")
    }),
    #[cfg(target_os = "windows")]
    ("Workspace bar opens its Battery panel", || {
        bar_opens_panel("battery")
    }),
    #[cfg(target_os = "windows")]
    ("Workspace bar opens its Volume panel", || {
        bar_opens_panel("volume")
    }),
    #[cfg(target_os = "windows")]
    (
        "Workspace bar on Outer rail reserves a side of the display, not the top",
        outer_rail_reserves_a_side,
    ),
    #[cfg(target_os = "windows")]
    (
        "Workspace bar Strip at the bottom keeps clear of the taskbar and the tiles",
        strip_at_the_bottom,
    ),
    #[cfg(target_os = "windows")]
    (
        "Workspace bar Rail on the left keeps clear of the taskbar and the tiles",
        rail_on_the_left,
    ),
    #[cfg(target_os = "windows")]
    (
        "Workspace bar Rail on the right keeps clear of the taskbar and the tiles",
        rail_on_the_right,
    ),
    #[cfg(target_os = "windows")]
    (
        "Workspace bar floating at a side keeps its margin and its gap to windows",
        floating_side_bar_keeps_its_margin,
    ),
    #[cfg(target_os = "windows")]
    (
        "windows a side Workspace bar pushed aside go back when Nimble quits",
        pushed_windows_go_back,
    ),
    #[cfg(target_os = "windows")]
    (
        "Workspace bar gives its space back only once when Nimble quits",
        bar_gives_space_back_once,
    ),
    #[cfg(target_os = "windows")]
    (
        "Workspace bar Card at the top keeps clear of the taskbar and the tiles",
        card_at_the_top,
    ),
    #[cfg(target_os = "windows")]
    (
        "Workspace bar Card at the bottom keeps clear of the taskbar and the tiles",
        card_at_the_bottom,
    ),
    #[cfg(target_os = "windows")]
    (
        "Workspace bar Islands at the top keeps clear of the taskbar and the tiles",
        islands_at_the_top,
    ),
    #[cfg(target_os = "windows")]
    (
        "Workspace bar Islands at the bottom keeps clear of the taskbar and the tiles",
        islands_at_the_bottom,
    ),
    #[cfg(target_os = "windows")]
    (
        "Workspace bar settings measure displays and draw previews with the bar off",
        bar_settings_with_the_bar_off,
    ),
    #[cfg(target_os = "linux")]
    (
        "bringing windows back leaves other virtual desktops alone",
        workspace_recovery_other_desktop,
    ),
    #[cfg(target_os = "linux")]
    (
        "a killed Nimble gets back a window started without a desktop entry",
        workspace_recovery_without_entry,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "dragging a window swaps and inserts",
        crate::drag_cases::swap_and_insert,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "dragging swaps and inserts with animation on",
        crate::drag_cases::swap_and_insert_animated,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "holding Ctrl drops a window in a zone",
        crate::drag_cases::zone_drop,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "holding Shift drops a window in a zone when chosen",
        crate::drag_cases::zone_drop_with_shift,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "a cancelled drag puts the window back",
        crate::drag_cases::cancelled,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "the zone key is followed while a move key drag stands still",
        crate::drag_cases::zone_key_while_still,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "resizing a window shares the space",
        crate::drag_cases::resized,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "resizing shares the space with animation on",
        crate::drag_cases::resized_animated,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "dragging in Scrolling swaps and stacks windows",
        crate::drag_cases::scrolling_strip,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    ("windows glide to their tiles", crate::drag_cases::animated),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "a Workspace change during a glide leaves every window on its tile",
        crate::drag_cases::workspace_change_mid_glide,
    ),
    #[cfg(target_os = "linux")]
    (
        "a Workspace change during a drag leaves every window on a tile",
        crate::drag_cases::workspace_change_mid_drag,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "windows jump to their tiles with animations off in the desktop",
        crate::drag_cases::reduced_motion,
    ),
    #[cfg(target_os = "windows")]
    ("tiles win over Windows Snap", crate::drag_cases::snapped),
    #[cfg(target_os = "windows")]
    (
        "dragging an outline swaps and inserts",
        crate::drag_cases::swap_and_insert_outlined,
    ),
    #[cfg(target_os = "windows")]
    (
        "dragging an outline drops a window in a zone",
        crate::drag_cases::zone_drop_outlined,
    ),
    #[cfg(target_os = "windows")]
    (
        "a cancelled outline drag puts the window back",
        crate::drag_cases::cancelled_outlined,
    ),
    #[cfg(target_os = "windows")]
    (
        "resizing an outline shares the space",
        crate::drag_cases::resized_outlined,
    ),
    #[cfg(target_os = "windows")]
    (
        "tiles win over Windows Snap when dragging an outline",
        crate::drag_cases::snapped_outlined,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "a minimised tile comes back to its own place",
        crate::drag_cases::minimised,
    ),
    #[cfg(target_os = "windows")]
    (
        "an app that resizes itself goes back to its tile",
        crate::drag_cases::resized_by_its_app,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "a maximised tile leaves the other alone and comes back to its own",
        crate::drag_cases::maximised,
    ),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    (
        "a tile maximised after a glide leaves the other alone",
        crate::drag_cases::maximised_after_a_glide,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 bar keeps focus, reserves space, hides for fullscreen and frees its space",
        x11_bar,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 bar sits beside the desktop's own panels",
        x11_bar_beside_panels,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 bar keeps its ultrawide place beside a side panel",
        x11_ultrawide_bar_beside_a_panel,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 bars on offset displays take space only from their own display",
        x11_bar_offset_displays,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 bar under another display leaves the inner edge to tiling",
        x11_bar_inner_edge,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 outer rails on side-by-side displays reserve their outer sides",
        x11_outer_rails,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 top and bottom bars on one display each reserve their edge",
        x11_top_and_bottom_bars,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 bar gives the keyboard back however its panel closes",
        x11_bar_keyboard,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 bar gives the keyboard back after hovering another bar",
        x11_bar_second_display,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 bar stays open when its window is asked to close",
        x11_bar_close_request,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 bar keeps tiles still for fullscreen",
        x11_bar_fullscreen_tiles,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 bar switches Workspaces, opens the Overview and makes room for Bench progress",
        x11_bar_workspaces,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 side bar switches Workspaces from its own column",
        x11_side_bar_workspaces,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 Overview stays open when opened straight after a Workspace switch",
        x11_overview_after_switch,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 bar lets a click beside its open panel through to the app behind",
        x11_bar_click_beside_panel,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 bar shows a Scrolling Workspace as it is on screen",
        x11_bar_scrolling,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 Open Teams raises a covered window and one minimised on another Workspace",
        x11_open_teams,
    ),
    #[cfg(target_os = "windows")]
    (
        "Workspaces switch every time across virtual desktops",
        crate::windows_cases::switches_across_virtual_desktops,
    ),
    #[cfg(target_os = "windows")]
    (
        "an app that closed to the tray on a hidden Workspace stays there",
        crate::windows_cases::closed_to_the_tray,
    ),
    #[cfg(target_os = "windows")]
    (
        "a full-screen window stays full screen after a Workspace switch",
        crate::windows_cases::full_screen_across_a_switch,
    ),
    #[cfg(target_os = "windows")]
    (
        "the bar at the bottom follows a taskbar that hides",
        crate::windows_cases::bar_follows_the_taskbar,
    ),
    #[cfg(target_os = "windows")]
    (
        "the bar gets its space back after Explorer restarts",
        crate::windows_cases::bar_after_explorer_restarts,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 windows without a known process hide with their Workspace",
        x11_unknown_process,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 an app that minimises to the tray hides with its Workspace",
        x11_minimises_to_tray,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 choosing hidden windows in turn switches to each one's Workspace",
        x11_choosing_hidden_windows,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 a mirrored display keeps Workspaces apart",
        x11_mirrored_display,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 bar stays when Nimble's own window covers the display",
        x11_bar_own_fullscreen,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 hidden windows come back after the window manager restarts",
        x11_window_manager_restart,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 windows are managed when the window manager starts after Nimble",
        x11_late_window_manager,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 a window that changes its class still hides with its Workspace",
        x11_changed_class,
    ),
    #[cfg(target_os = "linux")]
    (
        "X11 a window a dialog blocks stays on its Workspace",
        x11_blocked_window,
    ),
];

#[cfg(target_os = "linux")]
fn x11_unknown_process() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_windows(&system, 1)?;
    let _missing = AppWindow::open(&system, "No process", Process::Missing)?;
    let _unknown = AppWindow::open(&system, "Sandboxed process", Process::Unknown)?;
    nimble.keeps_tiling(3)?;
    let first = title(1);
    let windows = [&first as &str, "No process", "Sandboxed process"];
    nimble.cli(&["workspace-switch", "2"])?;
    expect_workspace(&system, &nimble, "2", &[], &windows)?;
    nimble.cli(&["workspace-switch", "1"])?;
    expect_workspace(&system, &nimble, "1", &windows, &[])
}

#[cfg(target_os = "linux")]
fn x11_minimises_to_tray() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_windows(&system, 2)?;
    let [first, second] = [1, 2].map(title);
    system.focus(&second)?;
    nimble.cli(&["workspace-send", "2"])?;
    let app = AppWindow::open(&system, "Tray app", Process::Known)?;
    app.leaves_for_the_tray_when_minimised();
    nimble.keeps_tiling(2)?;
    for _ in 0..3 {
        nimble.cli(&["workspace-switch", "2"])?;
        expect_workspace(&system, &nimble, "2", &[&second], &[&first])?;
        nimble.cli(&["workspace-switch", "1"])?;
        expect_workspace(&system, &nimble, "1", &[&first], &[&second])?;
        if app.mapped()? {
            return Err("Nimble took the app out of the tray.".into());
        }
        app.opens_from_the_tray()?;
        nimble.keeps_tiling(2)?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn x11_choosing_hidden_windows() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_windows(&system, 2)?;
    let [first, second] = [1, 2].map(title);
    system.focus(&second)?;
    nimble.cli(&["workspace-send", "2"])?;
    expect_workspace(&system, &nimble, "1", &[&first], &[&second])?;
    for _ in 0..12 {
        system.focus(&second)?;
        expect_workspace(&system, &nimble, "2", &[&second], &[&first])?;
        system.focus(&first)?;
        expect_workspace(&system, &nimble, "1", &[&first], &[&second])?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn x11_mirrored_display() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed_with_bars_on("LAPTOP=1280x800+0+0 PROJECTOR=1280x800+0+0")?;
    let _windows = nimble.open_windows(&system, 2)?;
    let [first, second] = [1, 2].map(title);
    system.focus(&second)?;
    nimble.cli(&["workspace-send", "2"])?;
    expect_workspace(&system, &nimble, "1", &[&first], &[&second])?;
    nimble.cli(&["workspace-switch", "2"])?;
    expect_workspace(&system, &nimble, "2", &[&second], &[&first])
}

#[cfg(target_os = "linux")]
fn x11_bar_own_fullscreen() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed_with_bar()?;
    wait_until("the bar shows", || Ok(system.viewable(BAR)))?;
    let _cover = AppWindow::open(&system, "Cover", Process::Of(nimble.pid))?;
    system.set_fullscreen("Cover", true)?;
    std::thread::sleep(Duration::from_millis(1500));
    if system.viewable(BAR) {
        return Ok(());
    }
    Err("Nimble's own window hid the bar.".into())
}

#[cfg(target_os = "linux")]
fn x11_window_manager_restart() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed()?;
    let windows = nimble.open_windows(&system, 4)?;
    let [first, second, third, fourth] = [1, 2, 3, 4].map(title);
    windows.tell("minimise 4")?;
    wait_until("you minimised window 4", || system.minimised(&fourth))?;
    for window in [&first, &second] {
        system.focus(window)?;
        nimble.cli(&["workspace-send", "2"])?;
    }
    expect_workspace(
        &system,
        &nimble,
        "1",
        &[&third],
        &[&first, &second, &fourth],
    )?;
    for stopped in [0, 300, 1500] {
        system.restart_openbox(Duration::from_millis(stopped))?;
        std::thread::sleep(Duration::from_millis(1500));
        nimble.cli(&["workspace-switch", "2"])?;
        expect_workspace(
            &system,
            &nimble,
            "2",
            &[&first, &second],
            &[&third, &fourth],
        )?;
        nimble.cli(&["workspace-switch", "1"])?;
        expect_workspace(
            &system,
            &nimble,
            "1",
            &[&third],
            &[&first, &second, &fourth],
        )?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn x11_late_window_manager() -> Result<(), String> {
    let system = System::open()?;
    system.log_in_with_a_late_openbox(Duration::from_secs(4))?;
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_windows(&system, 2)?;
    nimble.keeps_tiling(2)
}

#[cfg(target_os = "linux")]
fn x11_changed_class() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_windows(&system, 1)?;
    let app = AppWindow::open(&system, "Document", Process::Known)?;
    nimble.keeps_tiling(2)?;
    app.set_class("nimble-test-document")?;
    let first = title(1);
    nimble.cli(&["workspace-switch", "2"])?;
    expect_workspace(&system, &nimble, "2", &[], &[&first, "Document"])?;
    app.set_class("nimble-test-hidden-document")?;
    nimble.cli(&["workspace-switch", "1"])?;
    expect_workspace(&system, &nimble, "1", &[&first, "Document"], &[])?;
    system.focus("Document")?;
    nimble.cli(&["workspace-send", "2"])?;
    expect_workspace(&system, &nimble, "1", &[&first], &["Document"])
}

#[cfg(target_os = "linux")]
fn x11_blocked_window() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed()?;
    let main = AppWindow::open(&system, "Main", Process::Known)?;
    nimble.keeps_tiling(1)?;
    nimble.cli(&["workspace-switch", "2"])?;
    let help = AppWindow::open(&system, "Help", Process::Known)?;
    nimble.keeps_tiling(1)?;
    std::thread::sleep(Duration::from_millis(2500));
    nimble.cli(&["workspace-switch", "1"])?;
    expect_workspace(&system, &nimble, "1", &["Main"], &["Help"])?;
    main.blocked_behind(Some(&help))?;
    std::thread::sleep(Duration::from_millis(1500));
    nimble.cli(&["workspace-switch", "2"])?;
    let openbox_shows_them_together = &["Help", "Main"] as &[&str];
    let apart = system.window_manager()? != "Openbox";
    let (shown, hidden) = match apart {
        true => (&["Help"] as &[&str], &["Main"] as &[&str]),
        false => (openbox_shows_them_together, &[] as &[&str]),
    };
    expect_workspace(&system, &nimble, "2", shown, hidden)?;
    std::thread::sleep(Duration::from_millis(1500));
    expect_workspace(&system, &nimble, "2", shown, hidden)?;
    nimble.cli(&["workspace-switch", "1"])?;
    wait_until("the blocked window is in view", || system.shown("Main"))?;
    main.blocked_behind(None)?;
    for (shown, hidden, workspace) in [("Help", "Main", "2"), ("Main", "Help", "1")] {
        nimble.cli(&["workspace-switch", workspace])?;
        expect_workspace(&system, &nimble, workspace, &[shown], &[hidden])?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
const BAR: &str = "Workspace bar";

#[cfg(target_os = "linux")]
fn bar_panel(nimble: &mut Nimble) -> Result<Value, String> {
    let state = nimble.request(&json!({ "probe": "barState" }))?;
    Ok(state["panels"]
        .as_array()
        .and_then(|panels| panels.iter().find(|panel| panel["shown"] == json!(true)))
        .map_or(Value::Null, |panel| panel["panel"].clone()))
}

#[cfg(target_os = "linux")]
fn bar_painted(system: &System, nimble: &mut Nimble, layout: &str) -> Result<(), String> {
    const PAINTED: usize = 200;
    let mut window = None;
    wait_until("the bar has a window", || {
        window = bar_panels(nimble)?
            .iter()
            .filter(|panel| panel["layout"] == layout && panel["shown"] == json!(true))
            .find_map(|panel| panel["hits"].get(0).and_then(rect_of));
        Ok(window.is_some() && system.viewable(BAR))
    })?;
    let [left, top, right, bottom] = window.ok_or("The bar has no window.")?;
    wait_until("the bar paints its widgets", || {
        let image = system.capture()?;
        let width = image.width as usize;
        let painted = (top as usize..bottom as usize)
            .flat_map(|y| (left as usize..right as usize).map(move |x| (y * width + x) * 3))
            .filter(|at| image.rgb[*at..at + 3].iter().any(|channel| *channel > 40))
            .count();
        Ok(painted >= PAINTED)
    })
}

#[cfg(target_os = "linux")]
fn x11_bar() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start_with_bar(&[])?;
    let _windows = nimble.open_windows(&system, 1)?;
    wait_until("the bar shows with a top strut", || {
        Ok(system.viewable(BAR)
            && system
                .struts(BAR)
                .iter()
                .any(|strut| strut[2] > 0 && strut[9] > strut[8]))
    })?;
    bar_painted(&system, &mut nimble, "capsules")?;
    wait_until("clicks pass through the room under the capsule row", || {
        Ok(system
            .input_heights(BAR)
            .iter()
            .any(|&(height, input)| input > 0 && input + 20 <= height))
    })?;

    system.focus(&title(1))?;
    let app = system.watch(&title(1))?;
    system.set_fullscreen(&title(1), true)?;
    wait_until("a fullscreen app hides the bar", || {
        Ok(!system.viewable(BAR))
    })?;
    system.set_fullscreen(&title(1), false)?;
    wait_until("the bar comes back after fullscreen", || {
        Ok(system.viewable(BAR))
    })?;
    rest_on(&system, &mut nimble, "capsules", CLOCK)?;
    wait_until("resting on the clock opens its panel", || {
        Ok(bar_panel(&mut nimble)? == json!("clock"))
    })?;
    part_point(&mut nimble, "capsules", CLOCK_PANEL)?;
    let seen = app.seen()?;
    if seen.lost_focus > 0 {
        return Err(format!(
            "Showing the bar and resting on it took the keyboard from the app: {seen:?}"
        ));
    }

    let killed = std::process::Command::new("kill")
        .args(["-9", &nimble.pid.to_string()])
        .status()
        .map_err(|error| error.to_string())?;
    if !killed.success() {
        return Err("Could not kill Nimble.".into());
    }
    wait_until("a killed Nimble frees the bar's space", || {
        Ok(system.struts(BAR).is_empty())
    })
}

#[cfg(target_os = "linux")]
const CLOCK: &str = ".bar-device-clock";
#[cfg(target_os = "linux")]
const CLOCK_PANEL: &str = ".bar-panel[data-panel='clock']";

#[cfg(target_os = "linux")]
fn expect_bar(system: &System, what: &str, wanted: Frame) -> Result<(), String> {
    wait_until(what, || {
        let bars = system.frames(BAR);
        if bars.iter().any(|bar| {
            (bar.x, bar.y, bar.width) == (wanted.x, wanted.y, wanted.width)
                && (wanted.height == 0 || bar.height == wanted.height)
        }) {
            Ok(true)
        } else {
            Err(format!("The bar windows are {bars:?}, not {wanted:?}."))
        }
    })
}

#[cfg(target_os = "linux")]
fn expect_tile(
    system: &System,
    number: usize,
    what: &str,
    fits: impl Fn(Frame) -> bool,
) -> Result<(), String> {
    wait_until(what, || {
        let tile = require(system, number)?;
        if fits(tile) {
            Ok(true)
        } else {
            Err(format!("{} is at {tile:?}.", title(number)))
        }
    })
}

#[cfg(target_os = "linux")]
fn bar_row(nimble: &mut Nimble, wanted: &str) -> Result<i32, String> {
    let bar = bar_like(nimble, wanted)?;
    bar["hits"]
        .get(0)
        .and_then(rect_of)
        .map(|[_, top, _, bottom]| bottom - top)
        .ok_or_else(|| format!("The bar takes no clicks: {bar}"))
}

#[cfg(target_os = "linux")]
const GAP: i32 = 8;

#[cfg(target_os = "linux")]
fn x11_bar_beside_panels() -> Result<(), String> {
    const TOP: i32 = 28;
    const BOTTOM: i32 = 40;
    let frame = |x, y, width, height| Frame {
        x,
        y,
        width,
        height,
    };
    let system = System::open()?;
    let mut nimble = Nimble::start_managed_with_bar()?;
    let _windows = nimble.open_windows(&system, 1)?;
    expect_bar(
        &system,
        "the bar starts on the top edge",
        frame(0, 0, 1280, 0),
    )?;
    let row = bar_row(&mut nimble, "capsules")?;
    expect_tile(
        &system,
        1,
        "the window fills the space under the bar",
        |tile| tile.y == row + GAP,
    )?;

    let top = system.open_panel(Edge::Top, TOP as u16)?;
    expect_bar(
        &system,
        "the bar moves below the desktop's top panel",
        frame(0, TOP, 1280, 0),
    )?;
    expect_tile(&system, 1, "the window makes room for both", |tile| {
        tile.y == TOP + row + GAP
    })?;
    let bottom = system.open_panel(Edge::Bottom, BOTTOM as u16)?;
    expect_tile(
        &system,
        1,
        "the window ends above the bottom panel",
        |tile| tile.y == TOP + row + GAP && tile.y + tile.height == 800 - BOTTOM - GAP,
    )?;

    let display = bar_like(&mut nimble, "capsules")?["displayId"]
        .as_str()
        .ok_or("The bar names no display.")?
        .to_owned();
    set_bar_layout(&nimble, &display, "rail-left")?;
    // Monolith's side bar floats 8 points in from the edges it meets.
    let rail = |top: i32, bottom: i32| frame(8, top + 8, 48, 800 - top - bottom - 16);
    expect_bar(
        &system,
        "the rail stays between the desktop's panels",
        rail(TOP, BOTTOM),
    )?;
    drop(bottom);
    expect_bar(
        &system,
        "the rail grows when the bottom panel closes",
        rail(TOP, 0),
    )?;
    drop(top);
    expect_bar(
        &system,
        "the rail grows when the top panel closes",
        rail(0, 0),
    )
}

#[cfg(target_os = "linux")]
fn x11_ultrawide_bar_beside_a_panel() -> Result<(), String> {
    const PANEL: i32 = 62;
    let system = System::open()?;
    let _nimble = Nimble::start_with_bar_settings(
        "[bar.theme]\nid = \"monolith\"\n\n[bar.rules]\nexternal = \"monolith:top\"\nultrawide = \"monolith:left\"\n",
        &[("NIMBLE_TEST_X11_DISPLAYS", "WIDE=1280x540+0+0")],
    )?;
    let rail = |x| Frame {
        x,
        y: 8,
        width: 48,
        height: 524,
    };
    expect_bar(&system, "the ultrawide display has a side bar", rail(8))?;
    let _panel = system.open_panel(Edge::Left, PANEL as u16)?;
    expect_bar(
        &system,
        "the side bar moves beside the desktop's panel",
        rail(PANEL + 8),
    )
}

#[cfg(target_os = "linux")]
fn x11_bar_offset_displays() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start_managed_with_bars_on("LEFT=800x800+0+0 RIGHT=480x600+800+200")?;
    let _windows = nimble.open_windows(&system, 2)?;
    let bar = |x, y, width| Frame {
        x,
        y,
        width,
        height: 0,
    };
    expect_bar(&system, "the left display has a bar", bar(0, 0, 800))?;
    expect_bar(&system, "the right display has a bar", bar(800, 200, 480))?;
    let row = bar_row(&mut nimble, "LEFT")?;
    for number in [1, 2] {
        expect_tile(
            &system,
            number,
            "the left display loses only its own bar's row",
            |tile| tile.y == row + GAP && tile.y + tile.height == 800 - GAP,
        )?;
    }

    set_bar_layout(&nimble, "LEFT", "rail-right")?;
    expect_bar(
        &system,
        "the rail stands on the inner edge between the displays",
        Frame {
            x: 744,
            y: 8,
            width: 48,
            height: 784,
        },
    )?;
    wait_until("the windows end beside the rail", || {
        let (first, second) = (require(&system, 1)?, require(&system, 2)?);
        let end = (first.x + first.width).max(second.x + second.width);
        // Monolith keeps 64 points clear: its 8-point margin, the 48-point
        // bar and 8 more before the windows.
        if end == 800 - 64 - GAP {
            Ok(true)
        } else {
            Err(format!("The windows are at {first:?} and {second:?}."))
        }
    })?;
    expect_bar(&system, "the right bar stays put", bar(800, 200, 480))
}

#[cfg(target_os = "linux")]
fn open_clicked_clock(system: &System, nimble: &mut Nimble, bar: &str) -> Result<(), String> {
    click_part(system, nimble, bar, CLOCK)?;
    part_point(nimble, bar, CLOCK_PANEL)?;
    expect_keys(system, BAR, "a clicked panel takes the keyboard")
}

#[cfg(target_os = "linux")]
fn expect_keys(system: &System, title: &str, what: &str) -> Result<(), String> {
    wait_until(what, || {
        let (active, keys) = (system.focused()?, system.typing_in()?);
        if active == title && keys == title {
            Ok(true)
        } else {
            Err(format!("{active:?} is active and {keys:?} gets the keys."))
        }
    })
}

#[cfg(target_os = "linux")]
fn expect_returned(
    system: &System,
    nimble: &mut Nimble,
    title: &str,
    what: &str,
) -> Result<(), String> {
    wait_until(&format!("{what} closes the panel"), || {
        Ok(bar_panel(nimble)?.is_null())
    })?;
    expect_keys(
        system,
        title,
        &format!("{what} leaves the keyboard with {title}"),
    )
}

#[cfg(target_os = "linux")]
fn x11_bar_keyboard() -> Result<(), String> {
    let system = System::open()?;
    let panel = system.open_panel(Edge::Bottom, 40)?;
    let mut nimble = Nimble::start_with_bar(&[])?;
    let _windows = nimble.open_windows(&system, 2)?;
    bar_painted(&system, &mut nimble, "capsules")?;
    let (first, second) = (title(1), title(2));

    system.focus(&first)?;
    open_clicked_clock(&system, &mut nimble, "capsules")?;
    system.tap("Escape")?;
    expect_returned(&system, &mut nimble, &first, "Escape")?;

    open_clicked_clock(&system, &mut nimble, "capsules")?;
    system.click(system.client_fraction(&first, 0.5, 0.9)?)?;
    expect_returned(&system, &mut nimble, &first, "clicking the app")?;

    open_clicked_clock(&system, &mut nimble, "capsules")?;
    system.click((640, 780))?;
    expect_returned(
        &system,
        &mut nimble,
        &first,
        "clicking the desktop's own panel",
    )?;

    open_clicked_clock(&system, &mut nimble, "capsules")?;
    system.click((20, 700))?;
    expect_returned(&system, &mut nimble, &first, "clicking the empty desktop")?;

    open_clicked_clock(&system, &mut nimble, "capsules")?;
    system.click(system.client_fraction(&second, 0.5, 0.9)?)?;
    expect_returned(&system, &mut nimble, &second, "clicking another app")?;

    open_clicked_clock(&system, &mut nimble, "capsules")?;
    system.focus(&second)?;
    expect_returned(&system, &mut nimble, &second, "switching back to the app")?;

    open_clicked_clock(&system, &mut nimble, "capsules")?;
    system.focus(&first)?;
    expect_returned(&system, &mut nimble, &first, "switching to another app")?;

    open_clicked_clock(&system, &mut nimble, "capsules")?;
    system.key("Alt", true)?;
    let tabbed = system.tap("Tab");
    system.key("Alt", false)?;
    tabbed?;
    wait_until("Alt+Tab closes the panel", || {
        Ok(bar_panel(&mut nimble)?.is_null())
    })?;
    let mut chosen = String::new();
    wait_until("Alt+Tab gives an app the keyboard", || {
        chosen = system.typing_in()?;
        Ok((chosen == first || chosen == second) && system.focused()? == chosen)
    })?;
    let app = system.watch(&chosen)?;
    part_gone(&mut nimble, "capsules", CLOCK_PANEL)?;
    let seen = app.seen()?;
    drop(panel);
    if seen.lost_focus > 0 || system.typing_in()? != chosen {
        return Err(format!("{chosen} lost the keyboard again: {seen:?}"));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn x11_bar_second_display() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start_managed_with_bars_on("LEFT=640x800+0+0 RIGHT=640x800+640+0")?;
    let _windows = nimble.open_windows(&system, 1)?;
    system.focus(&title(1))?;
    open_clicked_clock(&system, &mut nimble, "LEFT")?;
    rest_on(&system, &mut nimble, "RIGHT", CLOCK)?;
    wait_until("only the hovered bar shows its panel", || {
        let (left, right) = (
            bar_like(&mut nimble, "LEFT")?,
            bar_like(&mut nimble, "RIGHT")?,
        );
        if left["panel"].is_null() && right["panel"] == "clock" {
            Ok(true)
        } else {
            Err(format!("The bars are {left} and {right}."))
        }
    })?;
    expect_keys(
        &system,
        &title(1),
        "hovering the second bar leaves the keyboard with the app",
    )?;
    click_part(&system, &mut nimble, "RIGHT", CLOCK)?;
    expect_keys(&system, BAR, "clicking the second clock takes the keyboard")?;
    part_point(&mut nimble, "LEFT", CLOCK)?;
    click_part(&system, &mut nimble, "LEFT", CLOCK)?;
    part_point(&mut nimble, "LEFT", CLOCK_PANEL)?;
    part_gone(&mut nimble, "RIGHT", CLOCK_PANEL)?;
    expect_keys(&system, BAR, "the keyboard moves to the first bar")?;
    system.tap("Escape")?;
    wait_until("Escape closes the last panel", || {
        Ok(bar_like(&mut nimble, "LEFT")?["panel"].is_null())
    })?;
    expect_keys(
        &system,
        &title(1),
        "the app gets back the keyboard two bars held",
    )
}

#[cfg(target_os = "linux")]
fn x11_bar_close_request() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start_with_bar(&[])?;
    let _windows = nimble.open_windows(&system, 1)?;
    bar_painted(&system, &mut nimble, "capsules")?;
    system.focus(&title(1))?;
    open_clicked_clock(&system, &mut nimble, "capsules")?;
    system.ask_to_close(BAR)?;
    wait_until("Nimble answers the request to close the bar", || {
        let state = nimble.request(&json!({ "probe": "barState" }))?;
        Ok(state["closeRequests"] == 1)
    })?;
    part_point(&mut nimble, "capsules", CLOCK_PANEL)?;
    if !system.viewable(BAR) {
        return Err("The bar closed.".into());
    }
    system.tap("Escape")?;
    expect_returned(&system, &mut nimble, &title(1), "Escape")
}

#[cfg(target_os = "linux")]
fn x11_bar_fullscreen_tiles() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed_with_bar()?;
    let _windows = nimble.open_windows(&system, 2)?;
    let mut before = None;
    wait_until("two windows share the space under the bar", || {
        before = tiled(&system)?.filter(|pair| system.viewable(BAR) && pair[0].y > 30);
        Ok(before.is_some())
    })?;
    let beside = system.watch(&title(2))?;
    system.set_fullscreen(&title(1), true)?;
    wait_until("a fullscreen app hides the bar", || {
        Ok(!system.viewable(BAR))
    })?;
    nimble.cli(&["status"])?;
    nimble.cli(&["reload"])?;
    system.set_fullscreen(&title(1), false)?;
    wait_until("the bar comes back after fullscreen", || {
        Ok(system.viewable(BAR))
    })?;
    let rows = |pair: [Frame; 2]| pair.map(|frame| (frame.y, frame.height));
    let mut after = None;
    wait_until("both windows share the space under the bar again", || {
        after = tiled(&system)?;
        Ok(after.map(rows) == before.map(rows))
    })?;
    let seen = beside.seen()?;
    if seen.heights.len() > 1 {
        return Err(format!(
            "The window beside the fullscreen app changed height: it was {before:?}, now {after:?}, with {seen:?}."
        ));
    }
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn require(system: &System, number: usize) -> Result<Frame, String> {
    system
        .frame(&title(number))?
        .ok_or_else(|| format!("{} is gone.", title(number)))
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn shown(system: &System, number: usize) -> Result<bool, String> {
    Ok(system.shown(&title(number))? && !system.minimised(&title(number))?)
}

/// Two windows side by side, level, and not overlapping.
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn side_by_side(system: &System) -> Result<Option<[Frame; 2]>, String> {
    let (first, second) = (require(system, 1)?, require(system, 2)?);
    let (left, right) = if first.x <= second.x {
        (first, second)
    } else {
        (second, first)
    };
    let level =
        left.y.abs_diff(right.y) <= TOLERANCE && left.height.abs_diff(right.height) <= TOLERANCE;
    // Windows frames can overlap a pixel or two at their invisible borders.
    let apart = left.x + left.width <= right.x + TOLERANCE as i32;
    Ok((level && apart).then_some([first, second]))
}

/// Two windows Nimble tiled: side by side, near the display's left edge
/// and close together, as the Workspaces' 8-pixel gaps put them. The test
/// app opens its windows side by side too, 40 pixels in and 60 apart, so a
/// busy machine can show them before Nimble tiles them. The limits leave
/// room for display scaling and Windows' invisible borders.
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub fn tiled(system: &System) -> Result<Option<[Frame; 2]>, String> {
    let Some(pair) = side_by_side(system)? else {
        return Ok(None);
    };
    let (left, right) = if pair[0].x <= pair[1].x {
        (pair[0], pair[1])
    } else {
        (pair[1], pair[0])
    };
    let gap = right.x - (left.x + left.width);
    Ok((left.x < 30 && gap < 30).then_some(pair))
}

/// Two windows Nimble tiled across the whole display. Two of three tiles are
/// close together too, but stop short of the display's right edge.
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn tiled_across(system: &System, area: Frame) -> Result<Option<[Frame; 2]>, String> {
    let edge = area.x + area.width;
    Ok(tiled(system)?.filter(|pair| {
        pair.iter()
            .any(|frame| (frame.x + frame.width).abs_diff(edge) < 30)
    }))
}

/// The two windows' frames, to explain a layout that never arrived.
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn frames_note(system: &System, error: String, tiles: Option<[Frame; 2]>) -> String {
    let now = (system.frame(&title(1)), system.frame(&title(2)));
    format!("{error} Windows now: {now:?}. Tiles baseline: {tiles:?}.")
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn fixed_size_window() -> Result<(), String> {
    let system = System::open()?;
    #[cfg(target_os = "linux")]
    wait_until("windows from earlier cases close", || {
        Ok(system.window_count() == 0)
    })?;
    let nimble = Nimble::start_managed()?;
    let windows = nimble.open_windows(&system, 2)?;
    nimble.keeps_tiling(2)?;
    windows.tell("open-fixed")?;
    wait_until("the fixed-size window opens", || {
        Ok(system.frame(&title(3))?.is_some())
    })?;
    nimble.keeps_tiling(2)?;
    let opened = require(&system, 3)?;
    windows.tell("open")?;
    wait_until("a fourth window opens", || {
        Ok(system.frame(&title(4))?.is_some())
    })?;
    nimble.keeps_tiling(3)?;
    let now = require(&system, 3)?;
    if now == opened {
        Ok(())
    } else {
        Err(format!(
            "The fixed-size window opened at {opened:?} and moved to {now:?}."
        ))
    }
}

/// A rule that names a title floats that window and leaves the app's other
/// windows tiled.
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn title_rule_window() -> Result<(), String> {
    let system = System::open()?;
    #[cfg(target_os = "linux")]
    wait_until("windows from earlier cases close", || {
        Ok(system.window_count() == 0)
    })?;
    let nimble = Nimble::start_managed_with_rules(&format!(
        "[[rules]]\ntitleRegex = \"^{}$\"\nmanage = \"float\"\n",
        title(3)
    ))?;
    let windows = nimble.open_windows(&system, 2)?;
    nimble.keeps_tiling(2)?;
    windows.tell("open")?;
    wait_until("the window the rule names opens", || {
        Ok(system.frame(&title(3))?.is_some())
    })?;
    nimble.keeps_tiling(2)?;
    windows.tell("open")?;
    wait_until("a fourth window opens", || {
        Ok(system.frame(&title(4))?.is_some())
    })?;
    nimble.keeps_tiling(3)
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn resize_past_the_size_limits() -> Result<(), String> {
    use crate::resize_limits;
    let system = System::open()?;
    let nimble = Nimble::start_managed_with_rules(&format!(
        "[pointer]\ndesktopMoveDragModifier = \"alt\"\n\n{}",
        resize_limits::float_rule()
    ))?;
    let windows = nimble.open_windows(&system, 1)?;
    resize_limits::far_edges_stay(&system, &nimble, &windows)
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn workspace_layouts() -> Result<(), String> {
    let system = System::open()?;
    // A window an earlier case launched closes on its own after a few
    // seconds; wait for it so it is not tiled with these.
    #[cfg(target_os = "linux")]
    wait_until("windows from earlier cases close", || {
        Ok(system.window_count() == 0)
    })?;
    let mut nimble = Nimble::start_managed()?;
    let area = nimble.work_area()?;
    let windows = nimble.open_windows(&system, 2)?;
    // The test app opens its windows side by side too, so the tiles are only
    // measured once Nimble has tiled them and they have settled.
    let tiles = settled("two windows share the display in Tiles", || tiled(&system))
        .map_err(|error| frames_note(&system, error, None))?;
    nimble.cli(&["cycle-layout"])?;
    wait_until(
        "Accordion stacks the windows with the others' edges showing",
        || {
            let (first, second) = (require(&system, 1)?, require(&system, 2)?);
            let overlap =
                (first.x + first.width).min(second.x + second.width) - first.x.max(second.x);
            Ok(overlap > 0 && first.width.abs_diff(tiles[0].width) > TOLERANCE)
        },
    )
    .map_err(|error| frames_note(&system, error, Some(tiles)))?;
    settled("Accordion settles", || {
        Ok(Some([require(&system, 1)?, require(&system, 2)?]))
    })
    .map_err(|error| frames_note(&system, error, Some(tiles)))?;
    nimble.cli(&["cycle-layout"])?;
    let wide = settled("Scrolling centres one window beside the other", || {
        for (order, centre) in [([1, 2], 0), ([1, 2], 1), ([2, 1], 0), ([2, 1], 1)] {
            let strip = Strip {
                system: &system,
                area,
                order: order.into(),
                amount: 12,
                tolerance: TOLERANCE,
            };
            if let Ok(frames) = strip.around(centre) {
                return Ok(Some(frames));
            }
        }
        Ok(None)
    })
    .map_err(|error| frames_note(&system, error, Some(tiles)))?;
    if wide.iter().any(|frame| frame.width <= tiles[0].width) {
        return Err(format!(
            "Scrolling made the windows no wider than Tiles: {wide:?} and {tiles:?}."
        ));
    }
    nimble.cli(&["cycle-layout"])?;
    wait_until("Zones put the windows in the first two thirds", || {
        Ok(side_by_side(&system)?.is_some_and(|zones| {
            zones
                .iter()
                .zip(&tiles)
                .all(|(zone, tile)| zone.width * 4 < tile.width * 3)
        }))
    })
    .map_err(|error| frames_note(&system, error, Some(tiles)))?;
    nimble.cli(&["cycle-layout"])?;
    let tiles_again = || {
        Ok(side_by_side(&system)?.is_some_and(|now| {
            now.iter()
                .zip(&tiles)
                .all(|(now, before)| now.near(*before, TOLERANCE))
        }))
    };
    wait_until("Tiles come back", &tiles_again)
        .map_err(|error| frames_note(&system, error, Some(tiles)))?;

    nimble.cli(&["layout", "float"])?;
    wait_until("Float leaves no window tiled", || {
        Ok(nimble.cli(&["status"])?["tiledWindows"] == 0)
    })?;
    windows.tell("reset 1")?;
    let moved = settled("the first window moves out of its tile", || {
        let frame = require(&system, 1)?;
        Ok((!frame.near(tiles[0], TOLERANCE) && !frame.near(tiles[1], TOLERANCE)).then_some(frame))
    })
    .map_err(|error| frames_note(&system, error, Some(tiles)))?;
    std::thread::sleep(Duration::from_millis(1400));
    let still = require(&system, 1)?;
    if !still.near(moved, TOLERANCE) {
        return Err(format!(
            "Float put the window back from {moved:?} to {still:?}."
        ));
    }
    nimble.cli(&["layout", "tiles"])?;
    // Floating windows join the new tiles in window-id order, which on Windows
    // is not the order they opened in, so either window may take either tile.
    wait_until("Tiles arrange the floating windows again", || {
        Ok(side_by_side(&system)?.is_some_and(|now| {
            let near = |order: [usize; 2]| {
                order
                    .iter()
                    .zip(&tiles)
                    .all(|(index, before)| now[*index].near(*before, TOLERANCE))
            };
            near([0, 1]) || near([1, 0])
        }))
    })
    .map_err(|error| frames_note(&system, error, Some(tiles)))
}

/// How far a tile may sit from where the layout puts it: the Workspaces'
/// 8-pixel gaps, display scaling and Windows' invisible borders.
#[cfg(any(target_os = "linux", target_os = "windows"))]
const LAYOUT_SLACK: i32 = 40;

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn near(value: i32, wanted: i32) -> bool {
    value.abs_diff(wanted) <= LAYOUT_SLACK as u32
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn frames_of(system: &System, count: usize) -> Result<Vec<Frame>, String> {
    (1..=count).map(|number| require(system, number)).collect()
}

/// The windows' frames once they have settled, read in window order.
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn settled_layout(
    system: &System,
    count: usize,
    what: &str,
    fits: impl Fn(&[Frame]) -> bool,
) -> Result<Vec<Frame>, String> {
    settled(what, || {
        let frames = frames_of(system, count)?;
        Ok(fits(&frames).then_some(frames))
    })
    .map_err(|error| format!("{error} Windows now: {:?}.", frames_of(system, count)))
}

/// Split as a spiral: one window down the left half, the other two one
/// above the other in the right half. Windows may open in any order, so any
/// window may take any tile.
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn split_spiral(frames: &[Frame], area: Frame) -> bool {
    let mut frames = frames.to_vec();
    frames.sort_by_key(|frame| (frame.x, frame.y));
    let [left, top, bottom] = frames[..] else {
        return false;
    };
    let middle = area.x + area.width / 2;
    near(left.x, area.x)
        && near(left.width, area.width / 2)
        && near(left.height, area.height)
        && [top, bottom].iter().all(|frame| {
            near(frame.x, middle)
                && near(frame.width, area.width / 2)
                && near(frame.height, area.height / 2)
        })
        && near(top.y, area.y)
        && near(bottom.y, area.y + area.height / 2)
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn split_three_windows() -> Result<(), String> {
    let system = System::open()?;
    #[cfg(target_os = "linux")]
    wait_until("windows from earlier cases close", || {
        Ok(system.window_count() == 0)
    })?;
    let mut nimble = Nimble::start_managed()?;
    let area = nimble.work_area()?;
    let _windows = nimble.open_windows(&system, 3)?;
    nimble.keeps_tiling(3)?;
    nimble.cli(&["layout", "split"])?;
    settled_layout(
        &system,
        3,
        "Split halves the windows into a spiral",
        |frames| split_spiral(frames, area),
    )?;
    nimble.keeps_tiling(3)
}

/// Main and stack with one main window at 60%: the main window fills the
/// main area on the side Auto picks for the display, and the other windows
/// stay inside the stack beside it, as tiles or as an Accordion.
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn main_and_stack_layout(frames: &[Frame], area: Frame) -> bool {
    let Some(main) = frames
        .iter()
        .copied()
        .max_by_key(|frame| frame.width * frame.height)
    else {
        return false;
    };
    let stack: Vec<Frame> = frames.iter().copied().filter(|f| *f != main).collect();
    if stack.len() + 1 != frames.len() {
        return false;
    }
    let inside = |frame: &Frame, region: Frame| {
        frame.x + LAYOUT_SLACK >= region.x
            && frame.y + LAYOUT_SLACK >= region.y
            && frame.x + frame.width <= region.x + region.width + LAYOUT_SLACK
            && frame.y + frame.height <= region.y + region.height + LAYOUT_SLACK
    };
    if area.width >= area.height * 2 {
        let side = area.width / 5;
        return near(main.x, area.x + side)
            && near(main.width, area.width * 3 / 5)
            && near(main.height, area.height)
            && stack.iter().all(|frame| {
                frame.x + frame.width <= main.x + LAYOUT_SLACK
                    || frame.x + LAYOUT_SLACK >= main.x + main.width
            });
    }
    let (main_area, stack_area) = if area.width >= area.height {
        let length = area.width * 3 / 5;
        (
            Frame {
                width: length,
                ..area
            },
            Frame {
                x: area.x + length,
                width: area.width - length,
                ..area
            },
        )
    } else {
        let length = area.height * 3 / 5;
        (
            Frame {
                height: length,
                ..area
            },
            Frame {
                y: area.y + length,
                height: area.height - length,
                ..area
            },
        )
    };
    near(main.x, main_area.x)
        && near(main.y, main_area.y)
        && near(main.width, main_area.width)
        && near(main.height, main_area.height)
        && stack.iter().all(|frame| inside(frame, stack_area))
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn main_and_stack_four_windows() -> Result<(), String> {
    let system = System::open()?;
    #[cfg(target_os = "linux")]
    wait_until("windows from earlier cases close", || {
        Ok(system.window_count() == 0)
    })?;
    let mut nimble = Nimble::start_managed()?;
    let area = nimble.work_area()?;
    let _windows = nimble.open_windows(&system, 4)?;
    nimble.keeps_tiling(4)?;
    nimble.cli(&["layout", "main-and-stack"])?;
    settled_layout(
        &system,
        4,
        "one window takes the main area and three stack beside it",
        |frames| main_and_stack_layout(frames, area),
    )?;
    nimble.keeps_tiling(4)
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn shown_bar(nimble: &mut Nimble) -> Result<Value, String> {
    let state = nimble.request(&json!({ "probe": "barState" }))?;
    state["panels"]
        .as_array()
        .and_then(|panels| {
            panels
                .iter()
                .rev()
                .filter(|panel| panel["shown"] == true)
                .max_by_key(|panel| panel["primary"] == true)
        })
        .cloned()
        .ok_or_else(|| format!("No Workspace bar shows: {state}"))
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn notice_is_on_screen(system: &System, nimble: &mut Nimble, says: &str) -> Result<bool, String> {
    let bar = shown_bar(nimble)?;
    let notice = nimble.request(&json!({ "probe": "barNotice", "label": bar["label"] }))?;
    if notice["says"] != says || notice["moving"] != false {
        return Err(format!("The notice is {notice}."));
    }
    let (Some(window), Some(card), Some(word)) = (
        rect_of(&bar["window"]),
        rect_of(&notice["card"]),
        rect_of(&notice["word"]),
    ) else {
        return Err(format!("The notice {notice} has no place in {bar}."));
    };
    let colour: Vec<u8> = serde_json::from_value(notice["colour"].clone()).unwrap_or_default();
    let [red, green, blue, alpha @ 230..=255] = colour[..] else {
        return Err(format!("The notice is see-through: {notice}."));
    };
    let distance = |seen: [u8; 3]| {
        seen.iter()
            .zip([red, green, blue])
            .map(|(seen, wanted)| u16::from(seen.abs_diff(wanted)))
            .max()
            .unwrap_or(0)
    };
    let image = system.capture()?;
    let y = window[1] + card[3] - 3;
    for part in [2, 5, 8] {
        let x = window[0] + card[0] + (card[2] - card[0]) * part / 10;
        let seen = image.pixel(x, y);
        if seen.is_none_or(|seen| distance(seen) > 263 - u16::from(alpha)) {
            return Err(format!(
                "The notice is cut off: the screen has {seen:?} at {x}, {y}, not {notice}. The bar is {bar}."
            ));
        }
    }
    let inked = (word[1]..word[3])
        .flat_map(|y| (word[0]..word[2]).map(move |x| (x, y)))
        .filter_map(|(x, y)| image.pixel(window[0] + x, window[1] + y))
        .filter(|&seen| distance(seen) > 120)
        .count();
    if inked < 40 {
        return Err(format!(
            "The notice's word is not on the screen: {inked} inked pixels in {notice}. The bar is {bar}."
        ));
    }
    Ok(true)
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn layout_notice_after_shortcut() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start_managed_with_layout_shortcut()?;
    wait_until("the bar draws its Workspaces", || {
        let label = shown_bar(&mut nimble)?["label"].clone();
        Ok(nimble.request(&json!({
            "probe": "barLabel",
            "label": label,
            "selector": "[aria-label='Workspace 1']",
        }))? == "Workspace 1")
    })?;
    let _windows = nimble.open_windows(&system, 2)?;
    wait_until("two windows share the display in Tiles", || {
        Ok(tiled(&system)?.is_some())
    })?;

    system.key("Control", true)?;
    let pressed = system
        .key("Alt", true)
        .and_then(|()| system.tap("L"))
        .and(system.key("Alt", false));
    pressed.and(system.key("Control", false))?;

    let mut problem = String::from("No notice was seen.");
    wait_until("the whole notice says the layout is Accordion", || {
        notice_is_on_screen(&system, &mut nimble, "Layout: Accordion").inspect_err(|error| {
            if !error.starts_with("The notice is {") && !error.contains("notice is null") {
                problem.clone_from(error);
            }
        })
    })
    .map_err(|error| {
        format!(
            "{error} Before that: {problem} Nimble's status is {:?}.",
            nimble.cli(&["status"])
        )
    })?;
    if tiled(&system)?.is_some() {
        return Err("The shortcut left the windows side by side.".into());
    }
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn scrolling_four_windows() -> Result<(), String> {
    let system = System::open()?;
    #[cfg(target_os = "linux")]
    wait_until("windows from earlier cases close", || {
        Ok(system.window_count() == 0)
    })?;
    let nimble = Nimble::start_managed_scrolling()?;
    let _windows = nimble.open_windows(&system, 4)?;
    scrolling::four_windows(&system, nimble, TOLERANCE, |name| system.minimised(name))
}

#[cfg(target_os = "linux")]
fn scrolling_unfocused_window() -> Result<(), String> {
    let system = System::open()?;
    wait_until("windows from earlier cases close", || {
        Ok(system.window_count() == 0)
    })?;
    let nimble = Nimble::start_managed_scrolling()?;
    let windows = nimble.open_windows(&system, 1)?;
    scrolling::unfocused_window(&system, nimble, &windows, TOLERANCE)
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn pointer_follows_focus() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_tiling("pointer = { followsFocus = \"window\" }\n", false)?;
    let _windows = nimble.open_windows(&system, 2)?;
    settled("two windows share the display", || tiled(&system))
        .map_err(|error| frames_note(&system, error, None))?;
    let (first, second) = (require(&system, 1)?, require(&system, 2)?);
    let inside = |frame: Frame, (x, y): (i32, i32)| {
        (frame.x..frame.x + frame.width).contains(&x)
            && (frame.y..frame.y + frame.height).contains(&y)
    };
    let pointer_in = |what: &str, frame: Frame| {
        wait_until(what, || {
            let at = system.pointer()?;
            if inside(frame, at) {
                Ok(true)
            } else {
                Err(format!("The pointer is at {at:?}, outside {frame:?}."))
            }
        })
    };
    system.focus(&title(1))?;
    pointer_in("the pointer comes to window 1", first)?;
    let spot = (first.x + 40, first.y + 40);
    system.point_at(spot)?;
    std::thread::sleep(Duration::from_millis(300));
    let (there, back) = if first.x < second.x {
        ("right", "left")
    } else {
        ("left", "right")
    };
    nimble.cli(&["focus", there])?;
    pointer_in("the pointer follows the focus to window 2", second)?;
    nimble.cli(&["focus", back])?;
    wait_until("the pointer returns to where it left window 1", || {
        let at = system.pointer()?;
        if at.0.abs_diff(spot.0) <= TOLERANCE && at.1.abs_diff(spot.1) <= TOLERANCE {
            Ok(true)
        } else {
            Err(format!("The pointer is at {at:?}, not {spot:?}."))
        }
    })
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn focus_follows_pointer() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_tiling("pointer = { focusFollows = true, delay = 150 }\n", false)?;
    let _windows = nimble.open_windows(&system, 2)?;
    settled("two windows share the display", || tiled(&system))
        .map_err(|error| frames_note(&system, error, None))?;
    let (first, second) = (require(&system, 1)?, require(&system, 2)?);
    let middle = |frame: Frame| (frame.x + frame.width / 2, frame.y + frame.height / 2);
    let focused_on = |what: &str, want: String| {
        wait_until(what, || {
            let focused = system.focused()?;
            if focused == want {
                Ok(true)
            } else {
                Err(format!("{focused} has focus, not {want}."))
            }
        })
    };
    system.point_at(middle(first))?;
    system.focus(&title(1))?;
    focused_on("window 1 has focus", title(1))?;
    system.point_at(middle(second))?;
    focused_on("window 2 takes focus from the pointer", title(2))?;
    system.focus(&title(1))?;
    focused_on("a key gives window 1 focus again", title(1))?;
    system.point_at((middle(second).0 + 10, middle(second).1 + 10))?;
    std::thread::sleep(Duration::from_millis(500));
    if system.focused()? != title(1) {
        return Err("Moving inside window 2 took focus without crossing into it.".into());
    }
    system.point_at(middle(first))?;
    std::thread::sleep(Duration::from_millis(100));
    system.point_at(middle(second))?;
    focused_on("crossing back into window 2 focuses it", title(2))
}

#[cfg(target_os = "windows")]
const DIALOG: &str = "Test dialog";

#[cfg(target_os = "windows")]
fn open_dialog(
    system: &System,
    windows: &TestWindows,
    owner: usize,
    over: Frame,
) -> Result<(), String> {
    let (x, y) = (over.x + over.width / 2, over.y + over.height / 2);
    windows.tell(&format!("open-dialog {owner} {x} {y}"))?;
    wait_until("the dialog opens", || system.shown(DIALOG))
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn close_window_in_front() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_windows(&system, 2)?;
    settled("two windows share the display", || tiled(&system))
        .map_err(|error| frames_note(&system, error, None))?;
    system.focus(&title(2))?;
    nimble.cli(&["close-window"])?;
    wait_until("the window in front closes", || {
        Ok(system.frame(&title(2))?.is_none())
    })?;
    std::thread::sleep(Duration::from_millis(500));
    require(&system, 1).map(|_| ())
}

#[cfg(target_os = "windows")]
fn focus_reaches_a_dialog() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed()?;
    let windows = nimble.open_windows(&system, 2)?;
    settled("two windows share the display", || tiled(&system))
        .map_err(|error| frames_note(&system, error, None))?;
    let (first, second) = (require(&system, 1)?, require(&system, 2)?);
    open_dialog(&system, &windows, 1, first)?;
    system.focus(&title(2))?;
    let toward = if first.x < second.x { "left" } else { "right" };
    nimble.cli(&["focus", toward])?;
    wait_until("the dialog has the keyboard", || {
        let focused = system.focused()?;
        if focused == DIALOG {
            Ok(true)
        } else {
            Err(format!("{focused:?} has the keyboard."))
        }
    })?;
    if nimble.cli(&["close-window"]).is_ok() {
        return Err("Close window reached past the dialog.".into());
    }
    std::thread::sleep(Duration::from_millis(1500));
    require(&system, 1)?;
    let back = if toward == "left" { "right" } else { "left" };
    nimble.cli(&["focus", back])?;
    wait_until("the window beside the blocked one takes focus", || {
        let focused = system.focused()?;
        if focused == title(2) {
            Ok(true)
        } else {
            Err(format!("{focused:?} has the keyboard."))
        }
    })
}

#[cfg(target_os = "windows")]
fn pointer_over_a_dialog() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_tiling("pointer = { focusFollows = true, delay = 150 }\n", false)?;
    let windows = nimble.open_windows(&system, 2)?;
    settled("two windows share the display", || tiled(&system))
        .map_err(|error| frames_note(&system, error, None))?;
    let (first, second) = (require(&system, 1)?, require(&system, 2)?);
    let middle = |frame: Frame| (frame.x + frame.width / 2, frame.y + frame.height / 2);
    system.point_at(middle(first))?;
    system.focus(&title(1))?;
    open_dialog(&system, &windows, 1, second)?;
    system.focus(DIALOG)?;
    std::thread::sleep(Duration::from_millis(200));
    system.point_at(middle(second))?;
    std::thread::sleep(Duration::from_millis(600));
    let focused = system.focused()?;
    if focused != DIALOG {
        return Err(format!("{focused:?} took focus from the dialog."));
    }
    system.point_at((middle(second).0, second.y + second.height - 40))?;
    wait_until("leaving the dialog focuses the window behind it", || {
        Ok(system.focused()? == title(2))
    })?;
    system.point_at(middle(first))?;
    wait_until("pointing at the blocked window focuses its dialog", || {
        Ok(system.focused()? == DIALOG)
    })
}

#[cfg(target_os = "windows")]
fn highlight_glides() -> Result<(), String> {
    let system = System::open()?;
    system.set_animations(true)?;
    let nimble = Nimble::start_with_settings("motion = \"glide\"\n")?;
    let _windows = nimble.open_windows(&system, 2)?;
    for focused in [1, 2, 1] {
        system.focus(&title(focused))?;
        wait_until(&format!("the highlight reaches {}", title(focused)), || {
            highlighted(&system, frame(&system, focused)?)
        })?;
    }
    if !system.highlight_uses_gpu()? {
        return Err("The highlight fell back to the layered window.".into());
    }
    let front = frame(&system, 1)?;
    let middle = (front.x + front.width / 2, front.y + front.height / 2);
    if !system.reachable(&title(1), middle)? {
        return Err("The highlight blocks the pointer from the window beneath it.".into());
    }
    for focused in [2, 1, 2] {
        system.focus(&title(focused))?;
        std::thread::sleep(Duration::from_millis(40));
    }
    wait_until("an interrupted glide ends on the last window", || {
        Ok(highlighted(&system, frame(&system, 2)?)? && !highlighted(&system, frame(&system, 1)?)?)
    })
}

#[cfg(target_os = "windows")]
fn taskbar_stays_in_front() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_with_settings("")?;
    let _windows = nimble.open_windows(&system, 1)?;
    let work = system.work_area()?;
    let display = system.capture()?;
    let bottom = display.height as i32;
    if work.y + work.height >= bottom {
        return Err("This case needs a taskbar along the bottom of the display.".into());
    }
    system.focus(&title(1))?;
    for reach in [work.y + work.height + 10, bottom - 1, bottom, bottom + 40] {
        let height = work.height / 2;
        system.place(
            &title(1),
            Frame {
                x: work.x + 200,
                y: reach - height,
                width: work.width / 2,
                height,
            },
        )?;
        let shown = frame(&system, 1)?;
        let middle = shown.x + shown.width / 2;
        let above = shown.y - HIGHLIGHT_WIDTH / 2;
        wait_until("the highlight reaches the window", || {
            let red = system.capture()?.pixel(middle, above);
            Ok(red.is_some_and(|[red, green, blue]| red > 200 && green < 80 && blue < 80))
        })?;
        std::thread::sleep(Duration::from_millis(700));
        if system.reachable(&title(1), (middle, work.y + work.height + 5))? {
            return Err(format!(
                "The taskbar went behind a window that ends at {reach} on a display {bottom} high."
            ));
        }
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn highlight_hides_while_moving() -> Result<(), String> {
    let system = System::open()?;
    system.show_contents_while_dragging(true)?;
    let nimble = Nimble::start_with_settings("hideWhileMoving = true\n")?;
    let _windows = nimble.open_windows(&system, 1)?;
    system.focus(&title(1))?;
    wait_until("the window is highlighted", || {
        highlighted(&system, frame(&system, 1)?)
    })?;
    let start = frame(&system, 1)?;
    let grip = (start.x + start.width / 2, start.y + 12);
    system.press(grip)?;
    let moved = (1..=10).try_for_each(|step| {
        std::thread::sleep(Duration::from_millis(20));
        system.point_at((grip.0 + 8 * step, grip.1 + 6 * step))
    });
    std::thread::sleep(Duration::from_millis(600));
    let held = frame(&system, 1).and_then(|now| Ok((now, highlighted(&system, now)?)));
    system.lift(grip)?;
    moved?;
    let (now, marked) = held?;
    if now == start {
        return Err("The window did not follow the pointer.".into());
    }
    if marked {
        return Err("The highlight showed while the window moved.".into());
    }
    wait_until("the highlight returns once the window is let go", || {
        highlighted(&system, frame(&system, 1)?)
    })
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn workspace_switching() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start_managed()?;
    let area = nimble.work_area()?;
    let windows = nimble.open_windows(&system, 3)?;
    wait_until("three windows are tiled", || {
        Ok((1..=3).all(|number| shown(&system, number).unwrap_or(false)))
    })?;
    windows.tell("minimise 3")?;
    wait_until("you minimised window 3", || system.minimised(&title(3)))?;
    // Another app goes to Workspace 2, where it is in front and holds the
    // foreground lock when Nimble switches back to Workspace 1.
    nimble.open_other_app(&system)?;
    system.focus(OTHER_WINDOW)?;
    nimble.cli(&["workspace-send", "2"])?;
    wait_until("the other app leaves Workspace 1", || {
        system.minimised(OTHER_WINDOW)
    })?;
    let tiles = settled("windows 1 and 2 share the display", || {
        tiled_across(&system, area)
    })
    .map_err(|error| frames_note(&system, error, None))?;
    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("Workspace 1's windows are minimised", || {
        Ok(system.minimised(&title(1))? && system.minimised(&title(2))?)
    })?;
    system.focus(OTHER_WINDOW)?;
    wait_until("the other app is in front on Workspace 2", || {
        Ok(system.focused()? == OTHER_WINDOW)
    })?;
    nimble.cli(&["workspace-switch", "1"])?;
    wait_until("switching back restores both tiles", || {
        Ok(shown(&system, 1)?
            && shown(&system, 2)?
            && require(&system, 1)?.near(tiles[0], TOLERANCE)
            && require(&system, 2)?.near(tiles[1], TOLERANCE))
    })?;
    if !system.minimised(&title(3))? {
        return Err("Switching Workspaces restored the window you minimised.".into());
    }
    system.focus(&title(2))?;
    nimble.cli(&["workspace-send", "2"])?;
    wait_until("the sent window is minimised with Workspace 2", || {
        Ok(shown(&system, 1)? && system.minimised(&title(2))?)
    })?;
    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("Workspace 2 shows the sent window", || {
        Ok(shown(&system, 2)? && system.minimised(&title(1))?)
    })
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn workspace_restored_window() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed()?;
    let windows = nimble.open_windows(&system, 2)?;
    wait_until("two windows are tiled", || {
        Ok(side_by_side(&system)?.is_some())
    })?;
    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("Workspace 1's windows are minimised", || {
        Ok(system.minimised(&title(1))? && system.minimised(&title(2))?)
    })?;
    windows.tell("restore 1")?;
    wait_until("restoring window 1 shows all of Workspace 1", || {
        Ok(shown(&system, 1)? && shown(&system, 2)?)
    })?;
    let status = nimble.cli(&["status"])?;
    let current = status["workspaces"]
        .as_array()
        .and_then(|all| all.iter().find(|workspace| workspace["active"] == true))
        .map(|workspace| workspace["name"].clone());
    if current != Some(json!("1")) {
        return Err(format!("Workspace 1 is not shown: {status}"));
    }
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn workspace_restored_minimised_window() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed()?;
    let windows = nimble.open_windows(&system, 2)?;
    wait_until("two windows are tiled", || {
        Ok(side_by_side(&system)?.is_some())
    })?;
    windows.tell("minimise 1")?;
    wait_until("you minimised window 1", || system.minimised(&title(1)))?;
    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("window 2 is hidden", || system.minimised(&title(2)))?;
    windows.tell("restore 1")?;
    system.focus(&title(1))?;
    wait_until("restoring window 1 shows all of Workspace 1", || {
        Ok(shown(&system, 1)? && shown(&system, 2)? && active_workspace(&nimble)? == "1")
    })
}

#[cfg(target_os = "linux")]
fn workspace_after_another_desktop() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_windows(&system, 2)?;
    wait_until("two windows are tiled", || {
        Ok(side_by_side(&system)?.is_some())
    })?;
    let away = system.virtual_desktop(&title(1))?;
    wait_until("Nimble lets go of the windows on the other desktop", || {
        Ok(nimble.cli(&["status"])?["tiledWindows"] == 0)
    })?;
    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("Workspace 2 is current", || {
        Ok(active_workspace(&nimble)? == "2")
    })?;
    away.finish()?;
    system.focus(&title(1))?;
    wait_until("Workspace 1 is current again", || {
        Ok(active_workspace(&nimble)? == "1" && shown(&system, 1)? && shown(&system, 2)?)
    })
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
pub fn active_workspace(nimble: &Nimble) -> Result<String, String> {
    let status = nimble.cli(&["status"])?;
    status["workspaces"]
        .as_array()
        .and_then(|all| all.iter().find(|workspace| workspace["active"] == true))
        .and_then(|workspace| workspace["name"].as_str())
        .map(str::to_owned)
        .ok_or_else(|| format!("No Workspace is shown: {status}"))
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn expect_workspace(
    system: &System,
    nimble: &Nimble,
    name: &str,
    shown: &[&str],
    hidden: &[&str],
) -> Result<(), String> {
    wait_until(
        &format!("Workspace {name} shows {shown:?} and hides {hidden:?}"),
        || {
            let active = active_workspace(nimble)?;
            let mut minimised = Vec::new();
            for window in shown.iter().chain(hidden) {
                if system.minimised(window)? {
                    minimised.push(*window);
                }
            }
            if active == name && minimised == hidden {
                return Ok(true);
            }
            Err(format!(
                "Workspace {active} is shown, {minimised:?} are minimised and {:?} has focus.",
                system.focused()?
            ))
        },
    )
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn bench_two_workspaces() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start_with_workspaces("Second")?;
    let _windows = nimble.open_windows(&system, 3)?;
    let [first, second, third] = [1, 2, 3].map(title);
    expect_workspace(&system, &nimble, "First", &[&first, &second, &third], &[])?;
    let displays = nimble.request(&json!({ "kind": "displays" }))?;
    if displays["supportsWorkspaces"] != true || displays["managesWorkspaces"] != true {
        return Err(format!("Benches cannot use Workspaces: {displays}"));
    }
    nimble.save_workspace_bench(
        "second",
        &[(&first, "first"), (&second, "second"), (&third, "second")],
    )?;
    let run = nimble.run_bench("activate")?;
    expect_workspace(&system, &nimble, "Second", &[&second, &third], &[&first])
        .map_err(|error| format!("{error} Nimble reported {run}"))?;
    wait_until("Workspace Second uses the saved Accordion", || {
        let (left, right) = (frame(&system, 2)?, frame(&system, 3)?);
        let overlap = (left.x + left.width).min(right.x + right.width) - left.x.max(right.x);
        if overlap * 2 > left.width {
            Ok(true)
        } else {
            Err(format!("The windows are at {left:?} and {right:?}."))
        }
    })?;
    let mut captured: Vec<(String, String)> = expect_captured(&mut nimble, &[1, 2, 3])?
        .iter()
        .map(|window| {
            let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
            (text(&window["title"]), text(&window["assignment"]["desk"]))
        })
        .collect();
    captured.sort();
    let expected = [(&first, "First"), (&second, "Second"), (&third, "Second")]
        .map(|(window, workspace)| (window.clone(), workspace.to_owned()));
    if captured != expected {
        return Err(format!("Nimble captured the Workspaces {captured:?}."));
    }
    system.focus(&second)?;
    nimble.cli(&["workspace-send-and-follow", "first"])?;
    expect_workspace(&system, &nimble, "First", &[&first, &second], &[&third])?;
    let run = nimble.run_bench("restore")?;
    expect_workspace(&system, &nimble, "First", &[&first], &[&second, &third])
        .map_err(|error| format!("{error} Nimble reported {run}"))
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn bench_resizing_window() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start_with_workspaces("Second")?;
    let _windows = nimble.open_windows(&system, 3)?;
    let [first, second, third] = [1, 2, 3].map(title);
    expect_workspace(&system, &nimble, "First", &[&first, &second, &third], &[])?;
    nimble.save_workspace_bench("first", &[(&third, "second")])?;
    nimble.run_bench("activate")?;
    expect_workspace(&system, &nimble, "First", &[&first, &second], &[&third])?;

    nimble.save_workspace_bench("first", &[(&second, "second")])?;
    let resizing = system.keep_resizing(&second)?;
    let before = frame(&system, 2)?;
    wait_until("the window resizes itself", || {
        Ok(frame(&system, 2)? != before)
    })?;
    let run = nimble.run_bench("activate")?;
    let placed = run["items"][0]["placements"].to_string();
    let waited = placed.contains("Window joined Workspace 'Second'.")
        || placed.contains("A window kept moving.");
    if !waited || !system.minimised(&third)? {
        return Err(format!("Nimble gave up on a moving window: {run}"));
    }
    drop(resizing);
    let run = nimble.run_bench("activate")?;
    expect_workspace(&system, &nimble, "First", &[&first], &[&second, &third])
        .map_err(|error| format!("{error} Nimble reported {run}"))
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn bench_late_window() -> Result<(), String> {
    let system = System::open()?;
    let _launches = CutLaunches(&system);
    let mut nimble = Nimble::start_with_workspaces("Second")?;
    let late = title(1);
    nimble.save_workspace_bench("first", &[(LAUNCHED_WINDOW, "first"), (&late, "second")])?;
    nimble.activate_bench(BENCH)?;
    wait_until("the Bench waits for the second window", || {
        let run = nimble.request(&json!({ "kind": "activation" }))?;
        let waiting = run["state"] == "running"
            && run["items"][0]["placements"]
                .as_array()
                .is_some_and(|placements| placements.len() == 2);
        if waiting {
            Ok(true)
        } else {
            Err(format!("Nimble reported {run}"))
        }
    })?;
    let _windows = nimble.open_windows(&system, 1)?;
    expect_workspace(&system, &nimble, "First", &[], &[&late])?;
    wait_until("the Bench finishes", || {
        Ok(nimble.request(&json!({ "kind": "activation" }))?["state"] == "finished")
    })?;
    nimble.cli(&["workspace-switch", "second"])?;
    expect_workspace(&system, &nimble, "Second", &[&late], &[])
}

#[cfg(target_os = "linux")]
fn window_on_second_workspace(
    system: &System,
) -> Result<(Nimble, crate::session::TestWindows, String), String> {
    let nimble = Nimble::start_with_workspaces("Second")?;
    let windows = nimble.open_windows(system, 1)?;
    nimble.open_other_app(system)?;
    let target = title(1);
    expect_workspace(system, &nimble, "First", &[&target, OTHER_WINDOW], &[])?;
    system.focus(&target)?;
    nimble.cli(&["workspace-send", "second"])?;
    expect_workspace(system, &nimble, "First", &[OTHER_WINDOW], &[&target])?;
    system.focus(OTHER_WINDOW)?;
    Ok((nimble, windows, target))
}

#[cfg(target_os = "linux")]
fn slow_window_manager() -> Result<(), String> {
    let system = System::open()?;
    let (nimble, _windows, target) = window_on_second_workspace(&system)?;
    system.pause_window_manager(Duration::from_secs(1))?;
    nimble.cli(&["workspace-switch", "second"])?;
    expect_workspace(&system, &nimble, "Second", &[&target], &[OTHER_WINDOW])?;
    expect_lasting_focus(&system, &target)
}

#[cfg(target_os = "linux")]
fn stuck_window_manager() -> Result<(), String> {
    let system = System::open()?;
    let (nimble, _windows, target) = window_on_second_workspace(&system)?;
    system.pause_window_manager(Duration::from_secs(4))?;
    if nimble.cli(&["workspace-switch", "second"]).is_ok() {
        return Err("Nimble switched while the window manager was stopped.".into());
    }
    wait_until("the window manager runs again", || {
        system.window_manager_runs()
    })?;
    wait_until("no window is left minimised", || {
        Ok(!system.minimised(OTHER_WINDOW)? && !system.minimised(&target)?)
    })?;
    nimble.cli(&["workspace-switch", "second"])?;
    nimble.cli(&["workspace-switch", "first"])?;
    expect_workspace(&system, &nimble, "First", &[OTHER_WINDOW], &[&target])
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn leader_app_workspace() -> Result<(), String> {
    let system = System::open()?;
    let _launches = CutLaunches(&system);
    let mut nimble = Nimble::start_with_workspaces("Second")?;
    let windows = nimble.open_windows(&system, 1)?;
    nimble.open_other_app(&system)?;
    let target = title(1);
    leaders_ready(&mut nimble)?;
    expect_workspace(&system, &nimble, "First", &[&target, OTHER_WINDOW], &[])?;
    system.focus(&target)?;
    nimble.cli(&["workspace-send", "second"])?;
    expect_workspace(&system, &nimble, "First", &[OTHER_WINDOW], &[&target])?;
    system.focus(OTHER_WINDOW)?;
    system.chord(HELD_CUT_KEY, "A")?;
    expect_workspace(&system, &nimble, "Second", &[&target], &[OTHER_WINDOW])?;
    expect_lasting_focus(&system, &target)?;
    expect_no_launch(&system)?;

    windows.tell("minimise 1")?;
    wait_until("you minimised the app's window", || {
        system.minimised(&target)
    })?;
    nimble.cli(&["workspace-switch", "first"])?;
    expect_workspace(&system, &nimble, "First", &[OTHER_WINDOW], &[&target])?;
    system.focus(OTHER_WINDOW)?;
    system.chord(HELD_CUT_KEY, "A")?;
    expect_workspace(&system, &nimble, "Second", &[&target], &[OTHER_WINDOW])?;
    expect_lasting_focus(&system, &target)?;
    expect_no_launch(&system)
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn leader_opens_on_workspace() -> Result<(), String> {
    let system = System::open()?;
    let _launches = CutLaunches(&system);
    let mut nimble = Nimble::start_with_workspaces("Second")?;
    nimble.open_other_app(&system)?;
    leaders_ready(&mut nimble)?;
    nimble.rename_second_workspace("Renamed")?;
    system.focus(OTHER_WINDOW)?;
    system.chord(HELD_CUT_KEY, "C")?;
    wait_until("the app opens", || system.shown(LAUNCHED_WINDOW))?;
    expect_workspace(
        &system,
        &nimble,
        "Renamed",
        &[LAUNCHED_WINDOW],
        &[OTHER_WINDOW],
    )?;
    system.close(LAUNCHED_WINDOW)?;

    nimble.cli(&["workspace-switch", "first"])?;
    expect_workspace(&system, &nimble, "First", &[OTHER_WINDOW], &[])?;
    system.focus(OTHER_WINDOW)?;
    system.chord(HELD_CUT_KEY, "D")?;
    wait_until("the app opens for a missing Workspace", || {
        system.shown(LAUNCHED_WINDOW)
    })?;
    expect_workspace(
        &system,
        &nimble,
        "First",
        &[OTHER_WINDOW, LAUNCHED_WINDOW],
        &[],
    )
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn leader_opens_on_running_app() -> Result<(), String> {
    let system = System::open()?;
    let _launches = CutLaunches(&system);
    let mut nimble = Nimble::start_with_workspaces("Second")?;
    let _windows = nimble.open_windows(&system, 1)?;
    nimble.open_other_app(&system)?;
    let running = title(1);
    leaders_ready(&mut nimble)?;
    expect_workspace(&system, &nimble, "First", &[&running, OTHER_WINDOW], &[])?;
    system.focus(OTHER_WINDOW)?;
    system.chord(HELD_CUT_KEY, "C")?;
    expect_lasting_focus(&system, &running)?;
    expect_no_launch(&system)?;
    expect_workspace(&system, &nimble, "First", &[&running, OTHER_WINDOW], &[])?;
    system.focus(OTHER_WINDOW)?;
    system.chord(HELD_CUT_KEY, "E")?;
    wait_until("the running app opens another window", || {
        system.shown(LAUNCHED_WINDOW)
    })?;
    expect_workspace(
        &system,
        &nimble,
        "First",
        &[&running, OTHER_WINDOW, LAUNCHED_WINDOW],
        &[],
    )
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn workspace_recovery() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_windows(&system, 2)?;
    wait_until("two windows are tiled", || {
        Ok(side_by_side(&system)?.is_some())
    })?;
    nimble.cli(&["workspace-switch", "2"])?;
    // Kill Nimble while it may still be minimising windows.
    let home = nimble.force_quit()?;
    let relaunched = Nimble::start_in(home)?;
    relaunched.cli(&["enable"])?;
    wait_until("relaunching Nimble brings both windows back", || {
        Ok(shown(&system, 1)? && shown(&system, 2)?)
    })?;
    relaunched.cli(&["workspace-switch", "2"])?;
    wait_until("windows hide again", || {
        Ok(system.minimised(&title(1))? && system.minimised(&title(2))?)
    })?;
    let recovered = relaunched.cli(&["bring-all-back"])?;
    if recovered["ownership"] != "disabled" {
        return Err(format!(
            "bring-all-back did not stop managing windows: {recovered}"
        ));
    }
    wait_until("Bring all windows back shows both windows", || {
        Ok(shown(&system, 1)? && shown(&system, 2)?)
    })
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn minimised_before_a_restart() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start_managed()?;
    let area = nimble.work_area()?;
    let windows = nimble.open_windows(&system, 3)?;
    nimble.keeps_tiling(3)?;
    windows.tell("minimise 3")?;
    wait_until("you minimised window 3", || system.minimised(&title(3)))?;
    settled("the other two share the display", || {
        tiled_across(&system, area)
    })?;
    nimble.request(&json!({ "probe": "prepareRestart" }))?;
    let relaunched = Nimble::start_in(nimble.force_quit()?)?;
    relaunched.cli(&["enable"])?;
    relaunched.keeps_tiling(2)?;
    settled("the two windows leave no gap after the restart", || {
        tiled_across(&system, area)
    })
    .map_err(|error| frames_note(&system, error, None))?;
    relaunched.cli(&["workspace-switch", "2"])?;
    wait_until("Workspace 1's windows are minimised", || {
        Ok(system.minimised(&title(1))? && system.minimised(&title(2))?)
    })?;
    relaunched.cli(&["workspace-switch", "1"])?;
    wait_until("Workspace 1's windows come back", || {
        Ok(shown(&system, 1)? && shown(&system, 2)?)
    })?;
    relaunched.keeps_tiling(2)?;
    if system.minimised(&title(3))? {
        Ok(())
    } else {
        Err("Nimble opened the window you minimised before it restarted.".into())
    }
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
pub fn main_window(nimble: &mut Nimble, probe: &str) -> Result<bool, String> {
    let shown = nimble.request(&json!({ "probe": probe }))?;
    shown
        .as_bool()
        .ok_or_else(|| format!("{probe} answered {shown}."))
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn login_start_stays_quiet() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    let tray = crate::tray::Tray::start()?;
    let mut managed = Nimble::start_managed()?;
    managed.request(&json!({ "probe": "prepareRestart" }))?;
    let mut nimble = Nimble::start_at_login(managed.force_quit()?)?;
    wait_until("window management stays off at login", || {
        Ok(nimble.cli(&["status"])?["loginManagementReason"]
            == "Resume window management at login is off.")
    })?;
    if main_window(&mut nimble, "mainWindowOpened")? {
        return Err("A login start opened the main window.".into());
    }
    nimble.open_again(&[LOGIN_ARG])?;
    if main_window(&mut nimble, "mainWindowShown")? {
        return Err("A second login start opened the main window.".into());
    }
    #[cfg(target_os = "linux")]
    {
        tray.has_an_icon()?;
        crate::login_start::outlast_the_tray_wait();
        if main_window(&mut nimble, "mainWindowShown")? {
            return Err("The main window opened beside its tray icon.".into());
        }
    }
    nimble.open_again(&[])?;
    wait_until("opening Nimble again shows the main window", || {
        main_window(&mut nimble, "mainWindowShown")
    })
}

#[cfg(target_os = "windows")]
fn lost_tray_icon() -> Result<(), String> {
    if !crate::system::has_taskbar() {
        return Ok(());
    }
    let mut nimble = Nimble::start()?;
    let wait = Duration::from_secs(40);
    wait_within(wait, "Nimble's icon is in the notification area", || {
        main_window(&mut nimble, "trayRegistered")
    })?;
    if !main_window(&mut nimble, "loseTrayIcon")? {
        return Err("The icon could not be removed.".into());
    }
    wait_within(wait, "the icon comes back", || {
        main_window(&mut nimble, "trayRegistered")
    })
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn update_after_login_start() -> Result<(), String> {
    let mut nimble = Nimble::start_managed()?;
    let folder: PathBuf =
        serde_json::from_value(nimble.request(&json!({ "probe": "dataFolder" }))?)
            .map_err(|error| error.to_string())?;
    let record = folder.join("last-run.json");
    nimble.request(&json!({ "probe": "prepareRestart" }))?;
    let home = nimble.force_quit()?;
    let text = std::fs::read(&record).map_err(|error| error.to_string())?;
    let mut run: Value = serde_json::from_slice(&text).map_err(|error| error.to_string())?;
    run["version"] = json!("0.0.1");
    std::fs::write(&record, run.to_string()).map_err(|error| error.to_string())?;
    let mut nimble = Nimble::start_at_login(home)?;
    wait_until("Nimble manages windows again after the update", || {
        Ok(nimble.cli(&["status"])?["ownership"] == "manager")
    })?;
    if main_window(&mut nimble, "mainWindowOpened")? {
        Ok(())
    } else {
        Err("The main window stayed hidden after the update.".into())
    }
}

/// The other app starts from a shell, so it has no desktop entry and
/// recovery knows it by its window class.
#[cfg(target_os = "linux")]
fn workspace_recovery_without_entry() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed()?;
    nimble.open_other_app(&system)?;
    wait_until("the other app is managed", || {
        Ok(nimble.cli(&["status"])?["tiledWindows"] == 1)
    })?;
    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("the other app is minimised", || {
        system.minimised(OTHER_WINDOW)
    })?;
    let home = nimble.force_quit()?;
    let relaunched = Nimble::start_in(home)?;
    let status = relaunched.cli(&["status"])?;
    if !status["recoveryError"].is_null() {
        return Err(format!("Recovery failed: {status}"));
    }
    relaunched.cli(&["enable"])?;
    wait_until("relaunching Nimble brings the window back", || {
        Ok(system.shown(OTHER_WINDOW)? && !system.minimised(OTHER_WINDOW)?)
    })
}

#[cfg(target_os = "linux")]
fn workspace_recovery_other_desktop() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start_managed()?;
    let _windows = nimble.open_windows(&system, 2)?;
    wait_until("two windows are tiled", || {
        Ok(side_by_side(&system)?.is_some())
    })?;
    nimble.cli(&["workspace-switch", "2"])?;
    wait_until("Workspace 1's windows are minimised", || {
        Ok(system.minimised(&title(1))? && system.minimised(&title(2))?)
    })?;
    let current = system.current_desktop()?;
    let other = u32::from(current == 0);
    system.send_to_desktop(&title(1), other)?;
    if !system.minimised(&title(1))? {
        return Err("Moving the hidden window to another desktop restored it.".into());
    }
    nimble.cli(&["bring-all-back"])?;
    wait_until("Bring all windows back restores both windows", || {
        Ok(!system.minimised(&title(1))? && !system.minimised(&title(2))?)
    })?;
    // Give the window manager time to act on any desktop change.
    std::thread::sleep(Duration::from_millis(300));
    if system.desktop_of(&title(1))? != Some(other) {
        return Err("Bringing the window back moved it to another virtual desktop.".into());
    }
    if system.current_desktop()? != current {
        return Err("Bringing the window back switched the virtual desktop.".into());
    }
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn shown_bars(nimble: &mut Nimble) -> Result<Value, String> {
    let mut state = Value::Null;
    wait_until("the Workspace bar shows and its space is reserved", || {
        state = nimble.request(&json!({ "probe": "barState" }))?;
        let panels = state["panels"].as_array().cloned().unwrap_or_default();
        Ok(!panels.is_empty()
            && panels
                .iter()
                .all(|panel| panel["shown"] == true && panel["reserved"] == true))
    })
    .map_err(|error| format!("{error} Last bar state: {state}"))?;
    Ok(state)
}

#[cfg(target_os = "windows")]
fn primary_window_height(nimble: &mut Nimble) -> Result<i64, String> {
    let state = nimble.request(&json!({ "probe": "barState" }))?;
    let panels = state["panels"].as_array().cloned().unwrap_or_default();
    let panel = panels
        .iter()
        .find(|panel| panel["primary"] == true)
        .or_else(|| panels.first())
        .ok_or_else(|| format!("No bar is open: {state}"))?;
    let window = &panel["window"];
    match (window[1].as_i64(), window[3].as_i64()) {
        (Some(top), Some(bottom)) => Ok(bottom - top),
        _ => Err(format!("The bar has no window: {state}")),
    }
}

/// A point inside the primary bar's grown window, below its row and outside
/// every part that takes clicks, once the open card has its hit area.
#[cfg(target_os = "windows")]
fn point_beside_card(nimble: &mut Nimble) -> Result<(i32, i32), String> {
    let mut state = Value::Null;
    let mut found = None;
    wait_until("the open panel has its own hit area", || {
        state = nimble.request(&json!({ "probe": "barState" }))?;
        let panels = state["panels"].as_array().cloned().unwrap_or_default();
        let Some(panel) = panels
            .iter()
            .find(|panel| panel["primary"] == true && !panel["panel"].is_null())
        else {
            return Ok(false);
        };
        let rect = |value: &Value| -> Option<[i32; 4]> {
            let numbers: Vec<i32> = value
                .as_array()?
                .iter()
                .filter_map(|n| n.as_i64().and_then(|n| i32::try_from(n).ok()))
                .collect();
            numbers.try_into().ok()
        };
        let Some(window) = rect(&panel["window"]) else {
            return Ok(false);
        };
        let hits: Vec<[i32; 4]> = panel["hits"]
            .as_array()
            .map(|hits| hits.iter().filter_map(rect).collect())
            .unwrap_or_default();
        if hits.len() < 2 {
            return Ok(false);
        }
        let inside = |x: i32, y: i32| {
            hits.iter().any(|[left, top, right, bottom]| {
                x >= *left && x < *right && y >= *top && y < *bottom
            })
        };
        let y = hits[0][3] + 12;
        found = (window[0] + 8..window[2] - 8)
            .step_by(16)
            .find(|x| !inside(*x, y))
            .map(|x| (x, y));
        Ok(found.is_some())
    })
    .map_err(|error| format!("{error} Last bar state: {state}"))?;
    found.ok_or_else(|| format!("No point beside the card: {state}"))
}

/// The open panel in the primary bar, if any.
#[cfg(target_os = "windows")]
fn open_panel(nimble: &mut Nimble) -> Result<Value, String> {
    let state = nimble.request(&json!({ "probe": "barState" }))?;
    Ok(state["panels"]
        .as_array()
        .and_then(|panels| panels.iter().find(|panel| panel["primary"] == true))
        .map_or(Value::Null, |panel| panel["panel"].clone()))
}

#[cfg(target_os = "windows")]
fn expect_system_detail(nimble: &mut Nimble, sampled: bool) -> Result<(), String> {
    let what = if sampled {
        "the top apps are read while a CPU or Memory panel is open"
    } else {
        "the top apps are no longer read"
    };
    wait_within(Duration::from_secs(10), what, || {
        let reading = nimble.request(&json!({ "probe": "systemReading" }))?;
        let detail = &reading["detail"];
        let ready = if sampled {
            detail["busiestApps"].is_array() && detail["largestApps"].is_array()
        } else {
            detail.is_null()
        };
        if ready {
            Ok(true)
        } else {
            Err(format!("{reading}"))
        }
    })
}

#[cfg(target_os = "windows")]
fn point_away_from_the_bar(system: &System) -> Result<(), String> {
    let work = system.work_area()?;
    system.point_at((work.x + work.width / 2, work.y + work.height / 2))
}

#[cfg(target_os = "windows")]
fn bar_opens_panel(panel: &str) -> Result<(), String> {
    let system = System::open()?;
    point_away_from_the_bar(&system)?;
    let mut nimble = Nimble::start_with_bar()?;
    shown_bars(&mut nimble)?;
    let _windows = nimble.open_windows(&system, 1)?;
    system.focus(&title(1))?;
    expect_lasting_focus(&system, &title(1))?;
    let resting = primary_window_height(&mut nimble)?;
    let is_system = matches!(panel, "cpu" | "memory");
    let first = if panel == "cpu" { "volume" } else { "cpu" };
    nimble.request(&json!({ "probe": "barOpenPanel", "panel": first }))?;
    expect_system_detail(&mut nimble, first == "cpu")?;
    if panel == "volume" {
        nimble.request(&json!({ "probe": "barClosePanel" }))?;
        expect_system_detail(&mut nimble, false)?;
        if primary_window_height(&mut nimble)? != resting {
            return Err("The bar stayed grown after its panel closed.".into());
        }
    }
    nimble.request(&json!({ "probe": "barOpenPanel", "panel": panel }))?;
    expect_focus(&system, "Workspace bar")?;
    expect_system_detail(&mut nimble, is_system)?;
    let device = nimble.request(&json!({ "probe": "deviceReading" }))?;
    if device["clock"].is_null() {
        return Err(format!("The device readings are missing: {device}"));
    }
    point_beside_card(&mut nimble)?;
    let settings = nimble.settings_path();
    let current = std::fs::read_to_string(&settings).map_err(|error| error.to_string())?;
    let next = nimble_lib::test_build::bar_without_percentages(&current)?;
    std::fs::write(&settings, next).map_err(|error| error.to_string())?;
    std::thread::sleep(Duration::from_millis(1500));
    if open_panel(&mut nimble)? != panel {
        return Err(format!(
            "A settings change in place closed the {panel} panel."
        ));
    }
    point_beside_card(&mut nimble)?;
    let grown = primary_window_height(&mut nimble)?;
    if grown < resting + 80 {
        return Err(format!(
            "A settings change in place clipped the {panel} panel to {grown} pixels, from a bar of {resting}."
        ));
    }
    Ok(())
}

#[cfg(target_os = "windows")]
type Point = (i32, i32);

#[cfg(target_os = "windows")]
fn clock_point(nimble: &mut Nimble) -> Result<(Point, Point), String> {
    let state = nimble.request(&json!({ "probe": "barState" }))?;
    let window = state["panels"]
        .as_array()
        .and_then(|panels| panels.iter().find(|panel| panel["primary"] == true))
        .and_then(|panel| rect_of(&panel["window"]))
        .ok_or_else(|| format!("No primary bar: {state}"))?;
    let mut drawn = None;
    wait_until("the bar draws its clock", || {
        let at = nimble.request(&json!({ "probe": "barClockPoint" }))?;
        drawn = at["x"].as_f64().zip(at["y"].as_f64());
        Ok(drawn.is_some())
    })?;
    let (x, y) = drawn.ok_or("The bar shows no clock.")?;
    let [left, top, right, bottom] = window;
    let point = (
        left + (x * f64::from(right - left)) as i32,
        top + (y * f64::from(bottom - top)) as i32,
    );
    Ok((point, (left + 8, bottom + 200)))
}

/// Resting the pointer on the clock opens its panel; clicking it then pins
/// the panel, which takes the keyboard, closes on Escape and hands the
/// keyboard back, as a panel opened by a click does.
#[cfg(target_os = "windows")]
fn expect_clicked_clock(system: &System, nimble: &mut Nimble, front: &str) -> Result<(), String> {
    system.focus(front)?;
    expect_lasting_focus(system, front)
        .map_err(|error| format!("{error} (before clicking the clock)"))?;
    let (point, below) = clock_point(nimble)?;
    system.point_at(point)?;
    wait_until("resting on the clock opens its panel", || {
        Ok(open_panel(nimble)? == "clock")
    })?;
    system.click(point)?;
    expect_focus(system, "Workspace bar")
        .map_err(|error| format!("{error} (after clicking the clock at {point:?})"))?;
    if open_panel(nimble)? != "clock" {
        return Err("Clicking the clock closed its panel instead of pinning it.".into());
    }
    system.tap("Escape")?;
    wait_until("Escape closes the clicked Clock panel", || {
        Ok(open_panel(nimble)?.is_null())
    })?;
    // Move the pointer off the bar so it cannot open the panel again.
    system.point_at(below)?;
    expect_lasting_focus(system, front)
        .map_err(|error| format!("{error} (after Escape closes the clicked Clock panel)"))
}

#[cfg(target_os = "windows")]
const QUICK_CLICKS: [(u64, &str); 4] = [
    (120, "Escape"),
    (120, "a click away"),
    (150, "Escape"),
    (300, "a click away"),
];

#[cfg(target_os = "windows")]
fn quick_clock_click_over_main_window() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start_with_bar()?;
    shown_bars(&mut nimble)?;
    nimble.request(&json!({ "probe": "mainWindow", "shown": true }))?;
    expect_quick_clock_clicks(&system, &mut nimble, MAIN_WINDOW)
}

#[cfg(target_os = "windows")]
fn quick_clock_click_over_console() -> Result<(), String> {
    let system = System::open()?;
    let console = system.open_console("Nimble clock console")?;
    let mut nimble = Nimble::start_with_bar()?;
    shown_bars(&mut nimble)?;
    expect_quick_clock_clicks(&system, &mut nimble, &console.title)
}

#[cfg(target_os = "windows")]
fn bar_stays_after_a_close_request() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start_with_bar()?;
    shown_bars(&mut nimble)?;
    let _windows = nimble.open_windows(&system, 1)?;
    system.focus(&title(1))?;
    expect_lasting_focus(&system, &title(1))?;
    nimble.request(&json!({ "probe": "barOpenPanel", "panel": "clock" }))?;
    expect_focus(&system, "Workspace bar")?;
    system.close_focused()?;
    wait_until("a close request closes the open panel", || {
        Ok(open_panel(&mut nimble)?.is_null())
    })?;
    expect_lasting_focus(&system, &title(1))?;
    let state = shown_bars(&mut nimble)?;
    if state["panels"]
        .as_array()
        .is_some_and(|panels| panels.iter().any(|panel| panel["window"].is_null()))
    {
        return Err(format!("A bar's window closed: {state}"));
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn expect_quick_clock_clicks(
    system: &System,
    nimble: &mut Nimble,
    front: &str,
) -> Result<(), String> {
    system.focus(front)?;
    expect_lasting_focus(system, front)?;
    let (clock, below) = clock_point(nimble)?;
    for (hover, dismissal) in QUICK_CLICKS {
        quick_clock_click(system, nimble, (clock, below), hover, dismissal)
            .map_err(|error| format!("{error} (clicked after {hover} ms over {front})"))?;
        system.focus(front)?;
        expect_lasting_focus(system, front)?;
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn quick_clock_click(
    system: &System,
    nimble: &mut Nimble,
    (clock, below): (Point, Point),
    hover: u64,
    dismissal: &str,
) -> Result<(), String> {
    system.point_at(below)?;
    system.hover_then_click(clock, Duration::from_millis(hover))?;
    let keyboard = wait_until("the click opens or pins the Clock panel", || {
        let state = nimble.request(&json!({ "probe": "barState" }))?;
        Ok(state["panels"].as_array().is_some_and(|panels| {
            panels
                .iter()
                .any(|panel| panel["panel"] == "clock" && panel["clicked"] == true)
        }))
    })
    .and_then(|()| expect_lasting_focus(system, "Workspace bar"));
    if dismissal == "Escape" {
        system.tap("Escape")?;
    } else {
        system.click(below)?;
    }
    let closed = wait_until(&format!("{dismissal} closes the Clock panel"), || {
        Ok(open_panel(nimble)?.is_null())
    });
    system.point_at(below)?;
    keyboard.and(closed)
}

/// Nimble's main window, which the desktop tests otherwise keep hidden.
#[cfg(target_os = "windows")]
const MAIN_WINDOW: &str = "Nimble";

/// With Nimble's own main window in front, a click on the bar can bring the
/// bar forward before its panel opens. A clicked panel must still take the
/// keyboard, close on Escape or a click away, and leave the main window
/// with the keyboard rather than staying stuck open.
#[cfg(target_os = "windows")]
fn expect_panels_over_main_window(system: &System, nimble: &mut Nimble) -> Result<(), String> {
    system.fill_work_area(MAIN_WINDOW)?;
    expect_lasting_focus(system, MAIN_WINDOW)
        .map_err(|error| format!("{error} (after showing the main window)"))?;
    expect_clicked_clock(system, nimble, MAIN_WINDOW)?;
    nimble.request(&json!({ "probe": "barOpenPanel", "panel": "clock" }))?;
    expect_focus(system, "Workspace bar")
        .map_err(|error| format!("{error} (after opening the Clock panel)"))?;
    let point = point_beside_card(nimble)?;
    system.click(point)?;
    wait_until("the panel closes after a click away", || {
        Ok(open_panel(nimble)?.is_null())
    })?;
    expect_lasting_focus(system, MAIN_WINDOW)
        .map_err(|error| format!("{error} (after a click beside the panel at {point:?})"))
}

/// Bench progress grows the bar window and puts it back afterwards.
#[cfg(target_os = "windows")]
fn expect_bench_room(nimble: &mut Nimble) -> Result<(), String> {
    let resting = primary_window_height(nimble)?;
    nimble.request(&json!({ "probe": "barExpand", "expanded": true }))?;
    let mut grown = resting;
    wait_until("the bar grows for Bench progress", || {
        grown = primary_window_height(nimble)?;
        Ok(grown > resting)
    })?;
    nimble.request(&json!({ "probe": "barExpand", "expanded": false }))?;
    wait_until("the bar returns to its row after Bench progress", || {
        Ok(primary_window_height(nimble)? == resting)
    })
}

#[cfg(target_os = "windows")]
fn bar_gallery_light() -> Result<(), String> {
    bar_gallery(false)
}

#[cfg(target_os = "windows")]
fn bar_gallery_dark() -> Result<(), String> {
    bar_gallery(true)
}

/// Saves `bar-<appearance>-<layout>.png` for each bar layout and
/// `panel-<appearance>-clock.png` into the report folder.
#[cfg(target_os = "windows")]
fn bar_gallery(dark: bool) -> Result<(), String> {
    let system = System::open()?;
    system.set_dark(dark)?;
    capture_gallery(&system, dark)
}

#[cfg(target_os = "windows")]
fn capture_gallery(system: &System, dark: bool) -> Result<(), String> {
    let appearance = if dark { "dark" } else { "light" };
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .ok_or("No repository root.")?
        .join(".playwright-mcp")
        .join("desktop-tests");
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let save = |name: String| -> Result<crate::session::Image, String> {
        let image = system.capture()?;
        let output = std::fs::File::create(folder.join(format!("{name}.png")))
            .map_err(|error| error.to_string())?;
        let mut encoder = png::Encoder::new(output, image.width, image.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&image.rgb))
            .map_err(|error| error.to_string())?;
        Ok(image)
    };
    // The desktop with no bar, to tell a painted bar from an empty window.
    let bare = system.capture()?;
    let mut nimble = Nimble::start_with_bar()?;
    let state = shown_bars(&mut nimble)?;
    let display = state["panels"]
        .as_array()
        .and_then(|panels| {
            panels
                .iter()
                .find(|panel| panel["primary"] == true)
                .or_else(|| panels.first())
        })
        .and_then(|panel| panel["displayId"].as_str())
        .ok_or_else(|| format!("No bar to photograph: {state}"))?
        .to_owned();
    let settings = nimble.settings_path();
    for layout in ["capsules", "full", "rail-left", "rail-right"] {
        let current = std::fs::read_to_string(&settings).map_err(|error| error.to_string())?;
        let next = nimble_lib::test_build::bar_layout_settings(&current, &display, layout)?;
        std::fs::write(&settings, next).map_err(|error| error.to_string())?;
        let mut last = Value::Null;
        wait_until(&format!("the bar shows the {layout} layout"), || {
            last = nimble.request(&json!({ "probe": "barState" }))?;
            Ok(last["panels"].as_array().is_some_and(|panels| {
                panels.iter().any(|panel| {
                    panel["displayId"] == display.as_str()
                        && panel["layout"] == layout
                        && panel["shown"] == true
                })
            }))
        })
        .map_err(|error| format!("{error} Last bar state: {last}"))?;
        // Let the page paint the new layout before the capture.
        std::thread::sleep(Duration::from_millis(800));
        let image = save(format!("bar-{appearance}-{layout}"))?;
        let window = last["panels"]
            .as_array()
            .and_then(|panels| {
                panels
                    .iter()
                    .find(|panel| panel["displayId"] == display.as_str())
            })
            .and_then(|panel| rect_of(&panel["window"]))
            .ok_or_else(|| format!("The {layout} bar has no window: {last}"))?;
        // No caption, frame or system menu on any bar window.
        for panel in last["panels"].as_array().into_iter().flatten() {
            let style = panel["style"].as_i64().unwrap_or(0);
            if style & 0x00CF_0000 != 0 {
                return Err(format!(
                    "A {layout} bar window has caption or frame styles {style:#x}: {panel}"
                ));
            }
        }
        let painted = changed_pixels(&bare, &image, window);
        if painted < PAINTED_PIXELS {
            return Err(format!(
                "The {layout} bar painted nothing: {painted} pixels in {window:?} differ from the bare desktop."
            ));
        }
        if layout == "capsules" {
            nimble.request(&json!({ "probe": "barOpenPanel", "panel": "clock" }))?;
            std::thread::sleep(Duration::from_millis(800));
            save(format!("panel-{appearance}-clock"))?;
            nimble.request(&json!({ "probe": "barClosePanel" }))?;
        }
    }
    Ok(())
}

/// Fewer changed pixels than this in a bar's window means it drew nothing:
/// a painted bar has at least a few widgets' worth of text and fill.
#[cfg(target_os = "windows")]
const PAINTED_PIXELS: usize = 200;

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn rect_of(value: &Value) -> Option<[i32; 4]> {
    let numbers: Vec<i32> = value
        .as_array()?
        .iter()
        .filter_map(|n| n.as_i64().and_then(|n| i32::try_from(n).ok()))
        .collect();
    numbers.try_into().ok()
}

/// How many pixels inside `[left, top, right, bottom]` differ clearly
/// between two captures of the same screen.
#[cfg(target_os = "windows")]
fn changed_pixels(
    before: &crate::session::Image,
    after: &crate::session::Image,
    [left, top, right, bottom]: [i32; 4],
) -> usize {
    if before.width != after.width || before.height != after.height {
        return usize::MAX;
    }
    let width = i32::try_from(after.width).unwrap_or(i32::MAX);
    let height = i32::try_from(after.height).unwrap_or(i32::MAX);
    let mut changed = 0;
    for y in top.max(0)..bottom.min(height) {
        for x in left.max(0)..right.min(width) {
            let at = (y as usize * after.width as usize + x as usize) * 3;
            let difference: i32 = (0..3)
                .map(|channel| {
                    (i32::from(before.rgb[at + channel]) - i32::from(after.rgb[at + channel])).abs()
                })
                .sum();
            if difference > 24 {
                changed += 1;
            }
        }
    }
    changed
}

/// Both windows' tiles once they have stayed side by side and unchanged for
/// a second, in the order Test window 1, Test window 2.
#[cfg(target_os = "windows")]
fn settled_tiles(system: &System) -> Result<[Frame; 2], String> {
    let mut last: Option<([Frame; 2], std::time::Instant)> = None;
    let mut settled = None;
    wait_until("the tiles hold still", || {
        let Some(now) = side_by_side(system)? else {
            last = None;
            return Ok(false);
        };
        match last {
            Some((before, since))
                if before
                    .iter()
                    .zip(&now)
                    .all(|(before, now)| before.near(*now, 0)) =>
            {
                if since.elapsed() >= Duration::from_secs(1) {
                    settled = Some(now);
                    return Ok(true);
                }
            }
            _ => last = Some((now, std::time::Instant::now())),
        }
        Ok(false)
    })?;
    settled.ok_or_else(|| "The tiles did not settle.".into())
}

#[cfg(target_os = "windows")]
fn bar_with_managed_workspaces() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start_managed_with_bar()?;
    shown_bars(&mut nimble)?;
    let _windows = nimble.open_windows(&system, 2)?;
    wait_until("two windows share the display in Tiles", || {
        Ok(side_by_side(&system)?.is_some())
    })?;
    nimble.request(&json!({ "probe": "barOpenPanel", "panel": "overview" }))?;
    let mut state = Value::Null;
    wait_until("the Overview gets its Workspace cards", || {
        state = nimble.request(&json!({ "probe": "barState" }))?;
        Ok(state["panels"].as_array().is_some_and(|panels| {
            panels
                .iter()
                .any(|panel| panel["panel"] == "overview" && panel["overview"].as_u64() > Some(0))
        }))
    })
    .map_err(|error| format!("{error} Last bar state: {state}"))?;
    nimble.request(&json!({ "probe": "barClosePanel" }))?;
    // Tiles settle with the bar's strip reserved; a fullscreen app must not
    // hand that strip back and move them. A new window can line up beside
    // the other before the manager has tiled it, so wait until the tiles
    // hold still for a second before taking the frame to compare.
    let tiled = settled_tiles(&system)?[1];
    system.cover_monitor(&title(1))?;
    let started = std::time::Instant::now();
    while started.elapsed() < Duration::from_secs(2) {
        let now = require(&system, 2)?;
        if !now.near(tiled, TOLERANCE) {
            return Err(format!(
                "{} moved from {tiled:?} to {now:?} while a fullscreen app covered the display.",
                title(2)
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn outer_rail_reserves_a_side() -> Result<(), String> {
    let mut nimble = Nimble::start_with_bar_settings(OUTER_RAILS, &[])?;
    let state = shown_bars(&mut nimble)?;
    if state["leftover"] != false {
        return Err(format!("Space is reserved that no bar holds: {state}"));
    }
    // A rail showing Workspaces keeps them in its own tab window, which is
    // not the rail and is left out here.
    let panels: Vec<Value> = state["panels"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|panel| panel["layout"] != json!("notch-tab"))
        .collect();
    if panels.is_empty() {
        return Err(format!("No rail shows: {state}"));
    }
    for panel in &panels {
        let layout = panel["layout"].as_str().unwrap_or_default();
        if !matches!(layout, "rail-left" | "rail-right") {
            return Err(format!("Outer rail showed as {layout}: {panel}"));
        }
        let strip = &panel["strip"];
        let side = |index: usize| strip[index].as_i64().unwrap_or_default();
        let (width, height) = (side(2) - side(0), side(3) - side(1));
        // The appbar holds a side: a rail's width, most of the display's
        // height. A top bar's strip would be wide and short.
        if !(width > 0 && height > width * 4) {
            return Err(format!(
                "The rail's appbar is {width} by {height} pixels: {panel}"
            ));
        }
    }
    nimble.stop()?;
    Ok(())
}

/// Whether `value` offers or shows the AI usage capsule, which Windows never
/// draws: in a list of capsule ids, or as a widget turned on. A widget kept
/// turned off draws nothing.
#[cfg(target_os = "windows")]
fn mentions_ai(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(|item| item == "ai" || mentions_ai(item)),
        Value::Object(fields) if fields.get("id") == Some(&json!("ai")) => {
            fields.get("enabled") != Some(&json!(false))
        }
        Value::Object(fields) => fields.values().any(mentions_ai),
        _ => false,
    }
}

#[cfg(target_os = "windows")]
fn bar_settings_with_the_bar_off() -> Result<(), String> {
    let mut nimble = Nimble::start()?;
    let status = nimble.request(&json!({ "probe": "barSettingsStatus" }))?;
    if status["enabled"] != false {
        return Err(format!("The bar is on in a new home: {status}"));
    }
    let displays = status["displays"].as_array().cloned().unwrap_or_default();
    if displays.is_empty() {
        return Err(format!("Settings measured no display: {status}"));
    }
    for display in &displays {
        let size = |index: usize| display["size"][index].as_f64().unwrap_or_default();
        if size(0) <= 0.0 || size(1) <= 0.0 {
            return Err(format!("A display has no size: {display}"));
        }
        if display["bars"].as_array().is_none_or(Vec::is_empty) {
            return Err(format!("A display has no bar to preview: {display}"));
        }
        let previews = display["previews"].as_object().cloned().unwrap_or_default();
        for preset in [
            "monolith",
            "ember",
            "halo",
            "capsule",
            "overdrive",
            "orchid",
            "folio",
            "transit",
            "tide",
        ] {
            if previews
                .get(preset)
                .and_then(Value::as_array)
                .is_none_or(Vec::is_empty)
            {
                return Err(format!("A display has no {preset} preview: {display}"));
            }
        }
    }
    if mentions_ai(&status) {
        return Err(format!(
            "Settings offer the AI usage capsule on Windows: {status}"
        ));
    }
    nimble.stop()
}

#[cfg(target_os = "windows")]
fn strip_at_the_bottom() -> Result<(), String> {
    preset_beside_taskbar("strip:bottom", "bottom")
}

#[cfg(target_os = "windows")]
fn rail_on_the_left() -> Result<(), String> {
    preset_beside_taskbar("rail:left", "rail-left")
}

#[cfg(target_os = "windows")]
fn rail_on_the_right() -> Result<(), String> {
    preset_beside_taskbar("rail:right", "rail-right")
}

#[cfg(target_os = "windows")]
fn floating_side_bar_keeps_its_margin() -> Result<(), String> {
    for (side, layout) in [("left", "rail-left"), ("right", "rail-right")] {
        let preset = format!("monolith:{side}");
        let rules = format!(
            "[bar.rules]\nbuiltin = \"{preset}\"\nexternal = \"{preset}\"\nultrawide = \"{preset}\"\n"
        );
        let mut nimble = Nimble::start_with_bar_settings(&rules, &[])?;
        let state = shown_bars(&mut nimble)?;
        for panel in state["panels"].as_array().into_iter().flatten() {
            let (Some(strip), Some(window)) = (rect_of(&panel["strip"]), rect_of(&panel["window"]))
            else {
                return Err(format!("The bar has no strip or window: {panel}"));
            };
            let room = (window[2] - window[0]) / 6;
            let sides = (window[0] - strip[0], strip[2] - window[2]);
            if panel["layout"] != layout || sides != (room, room) {
                return Err(format!(
                    "The {side} bar keeps {sides:?} pixels beside it, not {room}: {panel}"
                ));
            }
        }
        nimble.stop()?;
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn bar_gives_space_back_once() -> Result<(), String> {
    use std::sync::atomic::{AtomicBool, Ordering};
    let system = System::open()?;
    let whole = system.work_area()?;
    for _ in 0..2 {
        let mut nimble = Nimble::start_with_bar()?;
        shown_bars(&mut nimble)?;
        wait_until("Windows sets the bar's space aside", || {
            Ok(system.work_area()? != whole)
        })?;
        let stopped = AtomicBool::new(false);
        let (watching, started) = std::sync::mpsc::channel();
        let seen = std::thread::scope(|scope| {
            let stopped = &stopped;
            let watch = scope.spawn(move || {
                let system = System::open()?;
                let mut seen = vec![system.work_area()?];
                let _ = watching.send(());
                while !stopped.load(Ordering::Relaxed) {
                    let work = system.work_area()?;
                    if seen.last() != Some(&work) {
                        seen.push(work);
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                Ok::<_, String>(seen)
            });
            let _ = started.recv();
            let result = nimble.stop();
            std::thread::sleep(Duration::from_secs(1));
            stopped.store(true, Ordering::Relaxed);
            let seen = watch.join().map_err(|_| "The watch stopped.")??;
            result.map(|()| seen)
        })?;
        if seen.len() != 2 || seen[1] != whole {
            return Err(format!("The work area went through {seen:?}."));
        }
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn pushed_windows_go_back() -> Result<(), String> {
    let system = System::open()?;
    let first = Nimble::start_with_bar()?;
    let _windows = first.open_windows(&system, 2)?;
    first.stop()?;
    let work = system.work_area()?;
    let (y, width, height) = (work.y + 100, 500, 300);
    for (index, x) in [(1, work.x), (2, work.x + (work.width - width) / 2)] {
        system.place(
            &title(index),
            Frame {
                x,
                y,
                width,
                height,
            },
        )?;
    }
    let frames = || Ok::<_, String>([require(&system, 1)?, require(&system, 2)?]);
    let before = frames()?;
    let preset = "monolith:left";
    let mut nimble = Nimble::start_with_bar_settings(
        &format!(
            "[bar.rules]\nbuiltin = \"{preset}\"\nexternal = \"{preset}\"\nultrawide = \"{preset}\"\n"
        ),
        &[],
    )?;
    shown_bars(&mut nimble)?;
    wait_until("Windows moves the window out of the bar's space", || {
        Ok(frames()?[0] != before[0])
    })?;
    if frames()?[1] != before[1] {
        return Err("The bar moved a window beside it.".into());
    }
    nimble.stop()?;
    let mut last = before;
    wait_until("both windows are back where they were", || {
        last = frames()?;
        Ok(last == before)
    })
    .map_err(|error| format!("{error} They are at {last:?}, not {before:?}."))
}

#[cfg(target_os = "windows")]
fn card_at_the_top() -> Result<(), String> {
    preset_beside_taskbar("card:top", "capsules")
}

#[cfg(target_os = "windows")]
fn card_at_the_bottom() -> Result<(), String> {
    preset_beside_taskbar("card:bottom", "bottom")
}

#[cfg(target_os = "windows")]
fn islands_at_the_top() -> Result<(), String> {
    preset_beside_taskbar("islands:top", "capsules")
}

#[cfg(target_os = "windows")]
fn islands_at_the_bottom() -> Result<(), String> {
    preset_beside_taskbar("islands:bottom", "bottom")
}

#[cfg(target_os = "windows")]
fn corners(frame: Frame) -> [i64; 4] {
    let (x, y) = (i64::from(frame.x), i64::from(frame.y));
    [
        x,
        y,
        x + i64::from(frame.width),
        y + i64::from(frame.height),
    ]
}

#[cfg(target_os = "windows")]
fn overlaps(a: [i64; 4], b: [i64; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// The bar holds its own edge as an app bar: its strip and window stay off
/// the taskbar, the work area leaves the strip out, and tiles keep clear of
/// both.
#[cfg(target_os = "windows")]
fn preset_beside_taskbar(preset: &str, layout: &str) -> Result<(), String> {
    let system = &System::open()?;
    let rules = format!(
        "[bar.rules]\nnotched = \"{preset}\"\nbuiltin = \"{preset}\"\nexternal = \"{preset}\"\nultrawide = \"{preset}\"\n"
    );
    let mut nimble = Nimble::start_managed_with_bar_settings(&rules)?;
    let state = shown_bars(&mut nimble)?;
    if state["leftover"] != false {
        return Err(format!("Space is reserved that no bar holds: {state}"));
    }
    let panel = state["panels"]
        .as_array()
        .and_then(|panels| {
            panels
                .iter()
                .find(|panel| panel["primary"] == true && panel["layout"] != "notch-tab")
        })
        .cloned()
        .ok_or_else(|| format!("The primary display shows no bar: {state}"))?;
    if panel["layout"] != layout {
        return Err(format!(
            "The bar showed as {}, not {layout}: {panel}",
            panel["layout"]
        ));
    }
    let rect = |value: &Value| -> Result<[i64; 4], String> {
        let side = |index: usize| value[index].as_i64();
        match (side(0), side(1), side(2), side(3)) {
            (Some(left), Some(top), Some(right), Some(bottom)) => Ok([left, top, right, bottom]),
            _ => Err(format!("The bar has no strip or window: {panel}")),
        }
    };
    let (strip, window) = (rect(&panel["strip"])?, rect(&panel["window"])?);
    let taskbar = system.taskbar().map(corners);
    if let Some(taskbar) = taskbar
        && (overlaps(strip, taskbar) || overlaps(window, taskbar))
    {
        return Err(format!(
            "The bar's strip {strip:?} or window {window:?} overlaps the taskbar {taskbar:?}."
        ));
    }
    let work = corners(system.work_area()?);
    if overlaps(strip, work) {
        return Err(format!(
            "The work area {work:?} includes the bar's strip {strip:?}."
        ));
    }
    let _windows = nimble.open_windows(system, 2)?;
    for tile in settled_tiles(system)? {
        let tile = corners(tile);
        if overlaps(tile, strip) || taskbar.is_some_and(|taskbar| overlaps(tile, taskbar)) {
            return Err(format!(
                "A tile {tile:?} overlaps the bar's strip {strip:?} or the taskbar {taskbar:?}."
            ));
        }
    }
    nimble.stop()
}

#[cfg(target_os = "windows")]
fn bar_reserves_space() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start_with_bar()?;
    let state = shown_bars(&mut nimble)?;
    if state["leftover"] != false {
        return Err(format!("Space is reserved that no bar holds: {state}"));
    }
    let _windows = nimble.open_windows(&system, 1)?;
    system.focus(&title(1))?;
    expect_lasting_focus(&system, &title(1))
        .map_err(|error| format!("{error} (after the bar first shows)"))?;
    nimble.request(&json!({ "probe": "barOpenPanel", "panel": "clock" }))?;
    expect_focus(&system, "Workspace bar")?;
    nimble.request(&json!({ "probe": "barClosePanel" }))?;
    expect_lasting_focus(&system, &title(1))
        .map_err(|error| format!("{error} (after Escape closes the panel)"))?;
    // A click inside the grown bar window, beside the open card, reaches
    // the app beneath and closes the panel.
    // The bar watches the foreground to close a panel once another window
    // takes the keyboard, so open it only once the app holds focus.
    system.fill_work_area(&title(1))?;
    expect_lasting_focus(&system, &title(1))
        .map_err(|error| format!("{error} (after filling the work area)"))?;
    nimble.request(&json!({ "probe": "barOpenPanel", "panel": "clock" }))?;
    expect_focus(&system, "Workspace bar")?;
    let point = point_beside_card(&mut nimble)?;
    system.click(point)?;
    expect_lasting_focus(&system, &title(1))
        .map_err(|error| format!("{error} (after a click beside the panel at {point:?})"))?;
    wait_until("the panel closes after a click away", || {
        let state = nimble.request(&json!({ "probe": "barState" }))?;
        Ok(state["panels"]
            .as_array()
            .is_some_and(|panels| panels.iter().all(|panel| panel["panel"].is_null())))
    })?;
    expect_clicked_clock(&system, &mut nimble, &title(1))?;
    // A console in front is where Windows most often refused the bar the
    // keyboard.
    let console = system.open_console("Nimble bar console")?;
    let result = expect_clicked_clock(&system, &mut nimble, &console.title)
        .map_err(|error| format!("{error} (over a console window)"));
    drop(console);
    result?;
    nimble.request(&json!({ "probe": "mainWindow", "shown": true }))?;
    let result = expect_panels_over_main_window(&system, &mut nimble)
        .map_err(|error| format!("{error} (over Nimble's main window)"));
    nimble.request(&json!({ "probe": "mainWindow", "shown": false }))?;
    result?;
    system.focus(&title(1))?;
    expect_bench_room(&mut nimble)?;
    nimble.kill();
    let mut restarted = Nimble::start_with_bar()?;
    let state = shown_bars(&mut restarted)?;
    if state["leftover"] != false {
        return Err(format!("A killed Nimble left space reserved: {state}"));
    }
    expect_lasting_focus(&system, &title(1))
        .map_err(|error| format!("{error} (after a restart)"))?;
    system.cover_monitor(&title(1))?;
    let mut last = Value::Null;
    wait_until("the bar steps aside for a fullscreen app", || {
        last = restarted.request(&json!({ "probe": "barState" }))?;
        Ok(last["panels"]
            .as_array()
            .is_some_and(|panels| panels.iter().any(|panel| panel["shown"] == false)))
    })
    .map_err(|error| format!("{error} Last bar state: {last}"))?;
    expect_lasting_focus(&system, &title(1))
        .map_err(|error| format!("{error} (with a fullscreen app)"))
}

#[cfg(target_os = "windows")]
use crate::session::{OPENED_FOLDER, opened_folder};

#[cfg(target_os = "windows")]
fn terminal_commands() -> Result<(), String> {
    let terminal = crate::session::Terminal::open()?;
    let expect = |what: &str, output: std::process::Output, code: i32, stderr: &str| {
        let error = String::from_utf8_lossy(&output.stderr);
        if output.status.code() == Some(code) && error.contains(stderr) {
            Ok(())
        } else {
            Err(format!("{what} ended with {}: {error}", output.status))
        }
    };
    let stopped = "Nimble isn’t running.";
    expect(
        "status with Nimble closed",
        terminal.nimble(&["status"])?,
        1,
        stopped,
    )?;
    expect("nimble", terminal.nimble(&[])?, 0, "")?;
    wait_within(Duration::from_secs(15), "Nimble answers", || {
        Ok(terminal.nimble(&["status"])?.status.success())
    })?;
    expect(
        "status > file in PowerShell",
        terminal.powershell(
            "(Get-Command nimble).Name > name.txt; nimble status > status.txt; exit $LASTEXITCODE",
        )?,
        0,
        "",
    )?;
    let name = terminal.written("name.txt")?;
    if !name.to_lowercase().contains("nimble.com") {
        return Err(format!("PowerShell ran {name:?} for nimble."));
    }
    let status = terminal.written("status.txt")?;
    if !status.contains("\"ownership\"") {
        return Err(format!("PowerShell wrote {status:?} for nimble status."));
    }
    expect(
        "a command with too many arguments",
        terminal.powershell("nimble status extra; exit $LASTEXITCODE")?,
        2,
        "Invalid arguments",
    )?;
    terminal.quit_nimble()
}

const LEADER_MENU: &str = "Nimble leader";

/// Inside the text field, past its padding and any text the cases type.
const FIELD_POINT: (i32, i32) = (60, 26);
const TOLERANCE: u32 = 3;

fn captured(nimble: &mut Nimble) -> Result<Vec<Value>, String> {
    let mut open = nimble.request(&json!({ "kind": "openWindows" }))?;
    if open["available"] != true {
        return Err(format!("Nimble could not read the open windows: {open}"));
    }
    let Value::Array(windows) = open["windows"].take() else {
        return Err("Nimble sent no list of windows.".into());
    };
    Ok(windows
        .into_iter()
        .filter(|window| {
            window["title"]
                .as_str()
                .is_some_and(|title| title.starts_with("Test window "))
        })
        .collect())
}

fn expect_captured(nimble: &mut Nimble, numbers: &[usize]) -> Result<Vec<Value>, String> {
    let windows = captured(nimble)?;
    let mut found: Vec<String> = windows
        .iter()
        .filter_map(|window| window["title"].as_str().map(str::to_owned))
        .collect();
    found.sort();
    let expected: Vec<String> = numbers.iter().copied().map(title).collect();
    if found == expected {
        Ok(windows)
    } else {
        Err(format!(
            "Nimble captured {found:?} instead of {expected:?}."
        ))
    }
}

fn frame(system: &System, number: usize) -> Result<Frame, String> {
    system
        .frame(&title(number))?
        .ok_or_else(|| format!("{} is gone.", title(number)))
}

fn bench_capture() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let _windows = nimble.open_windows(&system, 2)?;
    let displays = nimble.request(&json!({ "kind": "displays" }))?;
    for window in expect_captured(&mut nimble, &[1, 2])? {
        let name = window["title"].as_str().unwrap_or_default().to_owned();
        let actual = system
            .frame(&name)?
            .ok_or_else(|| format!("{name} is gone."))?;
        let display = displays["displays"]
            .as_array()
            .and_then(|all| all.iter().find(|one| one["id"] == window["displayId"]))
            .ok_or_else(|| format!("{name} is on an unknown display."))?;
        for (edge, size, value) in [
            ("x", "width", actual.x),
            ("y", "height", actual.y),
            ("width", "width", actual.width),
            ("height", "height", actual.height),
        ] {
            let area = &display["workArea"];
            let start = area[edge].as_f64().filter(|_| edge != size).unwrap_or(0.0);
            let percent = (f64::from(value) - start) * 100.0 / area[size].as_f64().unwrap_or(1.0);
            let captured = window["rect"][edge].as_f64().unwrap_or(-100.0);
            if (captured - percent).abs() > 1.5 {
                return Err(format!(
                    "{name} has {edge} {percent:.1}% of the display, but Nimble captured {captured}%."
                ));
            }
        }
    }
    Ok(())
}

fn minimised_windows() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let windows = nimble.open_windows(&system, 2)?;
    expect_captured(&mut nimble, &[1, 2])?;
    windows.tell("minimise 1")?;
    wait_until("Test window 1 is minimised", || system.minimised(&title(1)))?;
    expect_captured(&mut nimble, &[2])?;
    windows.tell("restore 1")?;
    wait_until("Test window 1 is restored", || {
        system.minimised(&title(1)).map(|minimised| !minimised)
    })?;
    expect_captured(&mut nimble, &[1, 2]).map(drop)
}

fn expect_placed(system: &System, bench: &SavedBench) -> Result<(), String> {
    for (index, expected) in bench.frames.iter().enumerate() {
        let number = index + 1;
        wait_until(&format!("{} is placed", title(number)), || {
            let actual = frame(system, number)?;
            if actual.near(*expected, TOLERANCE) {
                Ok(true)
            } else {
                Err(format!("It is at {actual:?}, not {expected:?}."))
            }
        })?;
    }
    Ok(())
}

fn bench_placement() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let _windows = nimble.open_windows(&system, 2)?;
    let bench = nimble.save_bench()?;
    let run = nimble.run_bench("restore")?;
    expect_placed(&system, &bench).map_err(|error| format!("{error} Nimble reported {run}"))?;
    let mut focused = Ok(());
    for _ in 0..3 {
        system.focus(&title(2))?;
        system.allow_focus(nimble.pid)?;
        nimble.run_bench("switch")?;
        focused = wait_within(
            Duration::from_secs(2),
            "the Bench focuses Test window 1",
            || match system.focused()? {
                name if name == title(1) => Ok(true),
                name => Err(format!("{name:?} has focus.")),
            },
        );
        if focused.is_ok() {
            break;
        }
    }
    focused
}

#[cfg(target_os = "windows")]
fn bench_places_a_maximised_window() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let _windows = nimble.open_windows(&system, 2)?;
    let bench = nimble.save_bench()?;
    system.maximise(&title(1), true)?;
    wait_until("Test window 1 is maximised", || system.maximised(&title(1)))?;
    let run = nimble.run_bench("restore")?;
    expect_placed(&system, &bench).map_err(|error| format!("{error} Nimble reported {run}"))?;
    if system.maximised(&title(1))? {
        return Err("Test window 1 is still maximised.".into());
    }
    nimble.save_bench_filling_the_display()?;
    system.maximise(&title(1), true)?;
    wait_until("Test window 1 is maximised again", || {
        system.maximised(&title(1))
    })?;
    let run = nimble.run_bench("restore")?;
    if !system.maximised(&title(1))? {
        return Err(format!(
            "A window saved maximised lost that state. Nimble reported {run}"
        ));
    }
    Ok(())
}

pub fn highlighted(system: &System, around: Frame) -> Result<bool, String> {
    let image = system.capture()?;
    let out = HIGHLIGHT_WIDTH / 2;
    let (middle, centre) = (around.x + around.width / 2, around.y + around.height / 2);
    Ok([
        (middle, around.y - out),
        (middle, around.y + around.height + out - 1),
        (around.x - out, centre),
        (around.x + around.width + out - 1, centre),
    ]
    .into_iter()
    .all(|(x, y)| {
        image
            .pixel(x, y)
            .is_some_and(|[red, green, blue]| red > 200 && green < 80 && blue < 80)
    }))
}

fn focus_highlight() -> Result<(), String> {
    let system = System::open()?;
    let nimble = Nimble::start()?;
    let windows = nimble.open_windows(&system, 2)?;
    for (focused, other) in [(1, 2), (2, 1)] {
        system.focus(&title(focused))?;
        wait_until(&format!("only {} is highlighted", title(focused)), || {
            // A test window that opened last can take focus back late.
            if system.focused()? != title(focused) {
                system.focus(&title(focused))?;
            }
            Ok(highlighted(&system, frame(&system, focused)?)?
                && !highlighted(&system, frame(&system, other)?)?)
        })?;
    }
    let before = frame(&system, 2)?;
    windows.tell("minimise 2")?;
    wait_until("the minimised window loses its highlight", || {
        Ok(system.minimised(&title(2))? && !highlighted(&system, before)?)
    })
}

fn open_leader_menu(system: &System, nimble: &mut Nimble) -> Result<(), String> {
    open_leader_menu_over(system, nimble, &title(2))
}

fn open_leader_menu_over(system: &System, nimble: &mut Nimble, window: &str) -> Result<(), String> {
    system.focus(window)?;
    wait_until("the earlier leader menu closes", || {
        if system.shown(LEADER_MENU)? {
            Err(menu_state(system, nimble))
        } else {
            Ok(true)
        }
    })?;
    let mut opened = Ok(());
    for _ in 0..4 {
        system.tap(LEADER_KEY)?;
        opened = wait_within(Duration::from_secs(2), "the leader menu opens", || {
            if system.shown(LEADER_MENU)? {
                Ok(true)
            } else {
                Err(format!("The menu is hidden. {}", system.keyboard_focus()?))
            }
        });
        if opened.is_ok() {
            break;
        }
    }
    opened?;
    let focused = system.focused()?;
    if focused != window {
        return Err(format!(
            "{focused:?} took focus while opening the leader menu."
        ));
    }
    Ok(())
}

fn tap_leader() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let _windows = nimble.open_windows(&system, 2)?;
    let mut closed = Ok(());
    for _ in 0..3 {
        let bench = nimble.save_bench()?;
        open_leader_menu(&system, &mut nimble)?;
        let mut stale = false;
        for _ in 0..4 {
            system.tap("S")?;
            closed = wait_within(Duration::from_secs(2), "the leader menu closes", || {
                system.shown(LEADER_MENU).map(|shown| !shown)
            });
            if closed.is_ok() {
                return expect_placed(&system, &bench);
            }
            stale = nimble.revision()? != bench.revision;
            if stale {
                // Choosing from a changed configuration leaves a report open until it
                // is dismissed. The app below never lost focus, so focusing it does not.
                system.tap("Escape")?;
                closed_or_state(&system, &mut nimble)?;
                break;
            }
        }
        if !stale {
            break;
        }
    }
    closed.map_err(|error| format!("{error} {}", menu_state(&system, &mut nimble)))
}

fn expect_field(windows: &mut TestWindows, number: usize, expected: &str) -> Result<(), String> {
    wait_until(
        &format!("the focused text field contains {expected:?}"),
        || {
            let field = windows.field(number)?;
            if field == json!({ "text": expected, "focused": true }) {
                Ok(true)
            } else {
                Err(format!("The text field reports {field}."))
            }
        },
    )
}

/// A window that has just opened can miss a click, so this clicks until one lands.
/// The wait between clicks keeps two of them from making a double-click.
fn focus_field(system: &System, windows: &mut TestWindows, number: usize) -> Result<(), String> {
    let name = title(number);
    let mut focused = Ok(());
    for _ in 0..4 {
        system.focus(&name)?;
        system.click(system.client_point(&name, FIELD_POINT.0, FIELD_POINT.1)?)?;
        focused = wait_within(
            Duration::from_secs(2),
            &format!("the text field in {name} has focus"),
            || {
                let field = windows.field(number)?;
                if field["focused"] == true {
                    Ok(true)
                } else {
                    Err(format!(
                        "The text field reports {field}, and {:?} has focus.",
                        system.focused()?
                    ))
                }
            },
        );
        if focused.is_ok() {
            break;
        }
    }
    focused
}

fn menu_view(nimble: &mut Nimble) -> Result<Value, String> {
    nimble.request(&json!({ "probe": "leaderMenuView" }))
}

fn menu_state(system: &System, nimble: &mut Nimble) -> String {
    let view = menu_view(nimble).unwrap_or_else(Value::String);
    let capture = nimble
        .request(&json!({ "probe": "leaderCapture" }))
        .unwrap_or_else(Value::String);
    format!(
        "The menu is shown: {:?}, at {:?}. {:?} has focus. Capture: {capture}. View: {view}.",
        system.shown(LEADER_MENU),
        system.frame(LEADER_MENU),
        system.focused()
    )
}

fn expect_choices(system: &System, nimble: &mut Nimble, choice: &str) -> Result<(), String> {
    wait_until(&format!("the menu offers {choice}"), || {
        if button_position(&menu_view(nimble)?, choice).is_some() {
            Ok(true)
        } else {
            Err(menu_state(system, nimble))
        }
    })
}

fn button_position(view: &Value, choice: &str) -> Option<(f64, f64)> {
    let buttons = view["buttons"].as_array()?;
    let button = buttons.iter().find(|button| button["label"] == choice)?;
    Some((button["x"].as_f64()?, button["y"].as_f64()?))
}

/// A webview lays itself out a moment after its window changes size, and the menu
/// animates in. A person clicks a button that has stopped moving, so this does too.
fn click_choice(system: &System, nimble: &mut Nimble, choice: &str) -> Result<(), String> {
    let mut last = None;
    let mut target = None;
    wait_until(&format!("{choice} stops moving"), || {
        let view = menu_view(nimble)?;
        let Some((x, y)) = button_position(&view, choice) else {
            return Err(menu_state(system, nimble));
        };
        let far = system.client_fraction(LEADER_MENU, 1.0, 1.0)?;
        let origin = system.client_point(LEADER_MENU, 0, 0)?;
        let scale = view["scale"].as_f64().unwrap_or(1.0);
        let fills = [far.0 - origin.0, far.1 - origin.1]
            .into_iter()
            .zip([&view["size"][0], &view["size"][1]])
            .all(|(window, page)| {
                (f64::from(window) - page.as_f64().unwrap_or_default() * scale).abs() <= 2.0
            });
        let now = Some((system.client_fraction(LEADER_MENU, x, y)?, origin, far));
        if fills && view["moving"] == json!(false) && now == last {
            target = now;
            return Ok(true);
        }
        last = now;
        Err(menu_state(system, nimble))
    })?;
    let (point, ..) = target.ok_or_else(|| format!("No screen position for {choice}."))?;
    system.click(point)
}

fn closed_or_state(system: &System, nimble: &mut Nimble) -> Result<(), String> {
    closed(system).map_err(|error| format!("{error} {}", menu_state(system, nimble)))
}

fn closed(system: &System) -> Result<(), String> {
    wait_until("the leader menu closes", || {
        system.shown(LEADER_MENU).map(|shown| !shown)
    })
}

fn leader_keys_keep_focus() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let mut windows = nimble.open_windows(&system, 2)?;
    let bench = nimble.save_bench()?;
    leaders_ready(&mut nimble)?;
    focus_field(&system, &mut windows, 2)?;
    system.tap("A")?;
    expect_field(&mut windows, 2, "a")?;

    for kind in ["Tap", "Hold", "Shortcut"] {
        for (index, placed) in bench.frames.iter().enumerate() {
            let number = index + 1;
            windows.tell(&format!("reset {number}"))?;
            wait_until(&format!("{} leaves its Bench place", title(number)), || {
                Ok(!frame(&system, number)?.near(*placed, TOLERANCE))
            })?;
        }
        match kind {
            "Tap" => system.tap(LEADER_KEY)?,
            "Hold" => {
                system.key("F10", true)?;
                let shown = wait_until("the hold menu opens before F10 is released", || {
                    system.shown(LEADER_MENU)
                });
                system.key("F10", false)?;
                shown?;
            }
            "Shortcut" => {
                system.key("Control", true)?;
                system.key("Alt", true)?;
                system.key("K", true)?;
                // A person holds a shortcut for about this long.
                std::thread::sleep(Duration::from_millis(120));
                let typed = system.key("K", false);
                system.key("Alt", false)?;
                system.key("Control", false)?;
                typed?;
            }
            _ => unreachable!(),
        }
        let label = format!("{kind} menu leader menu");
        wait_until(&format!("{kind} opens the expected menu"), || {
            Ok(system.shown(LEADER_MENU)? && menu_view(&mut nimble)?["label"] == label)
        })?;
        expect_field(&mut windows, 2, "a")?;
        system.tap("Z")?;
        system.tap("P")?;
        expect_choices(&system, &mut nimble, "Named key")?;
        system.tap("F2")?;
        expect_choices(&system, &mut nimble, "Restore Test Bench")?;
        system.tap("Backspace")?;
        expect_choices(&system, &mut nimble, "Named key")?;
        system.tap("F2")?;
        expect_choices(&system, &mut nimble, "Restore Test Bench")?;
        expect_field(&mut windows, 2, "a")?;
        system.tap("Numpad1")?;
        closed_or_state(&system, &mut nimble)?;
        expect_placed(&system, &bench)?;
        focus_field(&system, &mut windows, 2)?;
        expect_field(&mut windows, 2, "a")?;
    }
    system.tap("B")?;
    expect_field(&mut windows, 2, "ab")
}

fn held_leader_runs_cuts() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let mut windows = nimble.open_windows(&system, 2)?;
    let bench = nimble.save_bench()?;
    leaders_ready(&mut nimble)?;
    focus_field(&system, &mut windows, 2)?;

    system.key("F10", true)?;
    let ran: Result<(), String> = (|| {
        wait_until("the hold menu opens before F10 is released", || {
            system.shown(LEADER_MENU)
        })?;
        for _ in 0..3 {
            for (index, placed) in bench.frames.iter().enumerate() {
                let number = index + 1;
                windows.tell(&format!("reset {number}"))?;
                wait_until(&format!("{} leaves its Bench place", title(number)), || {
                    Ok(!frame(&system, number)?.near(*placed, TOLERANCE))
                })?;
            }
            system.tap("S")?;
            expect_placed(&system, &bench)?;
            closed_or_state(&system, &mut nimble)?;
        }
        Ok(())
    })();
    system.key("F10", false)?;
    ran?;
    focus_field(&system, &mut windows, 2)?;
    system.tap("A")?;
    expect_field(&mut windows, 2, "a")
}

const COPIED_BEFORE: &str = "copied-before";

fn snippet_field(system: &System) -> Result<(Nimble, TestWindows), String> {
    let mut nimble = Nimble::start()?;
    let mut windows = nimble.open_windows(system, 2)?;
    add_snippet(nimble.home())?;
    wait_until("Nimble reads the snippet's leader", || {
        let loaded = nimble.leader(json!({ "kind": "load" }))?;
        Ok(loaded.to_string().contains("Text menu"))
    })?;
    leaders_ready(&mut nimble)?;
    copy(&windows, COPIED_BEFORE)?;
    expect_copied(&mut windows, "the clipboard holds the text copied first")?;
    focus_field(system, &mut windows, 2)?;
    system.tap("X")?;
    expect_field(&mut windows, 2, "x")?;
    Ok((nimble, windows))
}

fn expect_copied(windows: &mut TestWindows, what: &str) -> Result<(), String> {
    wait_until(what, || {
        let now = copied(windows)?;
        if now == COPIED_BEFORE {
            Ok(true)
        } else {
            Err(format!("It holds {now:?}."))
        }
    })
}

fn expect_given_back(windows: &mut TestWindows, what: &str) -> Result<(), String> {
    const AS_SOON_AS_A_PERSON_LOOKS: Duration = Duration::from_millis(700);
    std::thread::sleep(AS_SOON_AS_A_PERSON_LOOKS);
    expect_copied(windows, what)
}

fn open_text_menu(system: &System) -> Result<(), String> {
    wait_until("the leader menu opens", || {
        system.tap("F2")?;
        std::thread::sleep(Duration::from_millis(500));
        system.shown(LEADER_MENU)
    })
}

fn snippet_key() -> Result<(), String> {
    let system = System::open()?;
    let (mut nimble, mut windows) = snippet_field(&system)?;
    open_text_menu(&system)?;
    wait_until("the snippets for the app in front are offered", || {
        offers_the_front_app_s_snippets(&mut nimble)
    })?;
    system.tap("E")?;
    closed_or_state(&system, &mut nimble)?;
    expect_field(&mut windows, 2, "xabcd")?;
    expect_given_back(&mut windows, "the clipboard holds what it did before")?;
    system.tap("Z")?;
    expect_field(&mut windows, 2, "xabzcd")?;
    open_text_menu(&system)?;
    system.tap("C")?;
    closed_or_state(&system, &mut nimble)?;
    expect_field(&mut windows, 2, "xabz<copied-before>cd")?;
    expect_given_back(&mut windows, "the clipboard still holds the text it gave")
}

fn expect_snippets(
    nimble: &mut Nimble,
    filter: &str,
    choices: &[&str],
    chosen: &str,
) -> Result<(), String> {
    wait_until(&format!("{filter:?} finds {choices:?}"), || {
        let view = menu_view(nimble)?;
        let found = view["list"] == "Snippets"
            && view["filter"] == filter
            && view["choices"] == json!(choices)
            && view["chosen"] == chosen;
        if found {
            Ok(true)
        } else {
            Err(format!("The menu shows {view}."))
        }
    })
}

fn clock() -> u128 {
    std::time::UNIX_EPOCH
        .elapsed()
        .map_or(0, |now| now.as_millis())
}

fn snippet_paste() -> Result<(), String> {
    let system = System::open()?;
    let (mut nimble, mut windows) = snippet_field(&system)?;
    open_text_menu(&system)?;
    system.tap("S")?;
    expect_snippets(&mut nimble, "", &[SNIPPET_HERE, SNIPPET], SNIPPET_HERE)?;
    system.tap("R")?;
    system.tap("E")?;
    expect_snippets(&mut nimble, "re", &[SNIPPET], SNIPPET)?;
    system.tap("Enter")?;
    eprintln!("Snippet paste: Enter at {} ms", clock());
    closed_or_state(&system, &mut nimble)?;
    expect_field(&mut windows, 2, "xabcd")?;
    expect_given_back(&mut windows, "the clipboard holds what it did before")?;
    system.tap("Z")?;
    expect_field(&mut windows, 2, "xabzcd")?;
    open_text_menu(&system)?;
    system.tap("S")?;
    expect_snippets(&mut nimble, "", &[SNIPPET_HERE, SNIPPET], SNIPPET_HERE)?;
    for key in ["R", "E", "Enter"] {
        system.tap(key)?;
    }
    eprintln!("Snippet paste: typed, then Enter at {} ms", clock());
    closed_or_state(&system, &mut nimble)?;
    expect_field(&mut windows, 2, "xabzabcdcd")?;
    expect_given_back(&mut windows, "the clipboard holds what it did before")
}

#[cfg(target_os = "linux")]
fn snippet_hyper() -> Result<(), String> {
    let system = System::open()?;
    let (mut nimble, mut windows) = snippet_field(&system)?;
    let chord = format!(
        "\n[leaders.quick]\nname = \"Quick keys\"\nhelpMode = \"never\"\ntrigger = {{ key = \"\", mode = \"hyper\" }}\n\n[leaders.quick.keys]\nj = {{ snippet = \"{SNIPPET}\" }}\n"
    );
    let settings = nimble.home().join(".config/nimble/settings.toml");
    let saved = std::fs::read_to_string(&settings).map_err(|error| error.to_string())?;
    std::fs::write(&settings, saved + &chord).map_err(|error| error.to_string())?;
    wait_until("Nimble reads the Hyper leader", || {
        let loaded = nimble.leader(json!({ "kind": "load" }))?;
        Ok(loaded.to_string().contains("Quick keys"))
    })?;
    nimble.leader(json!({ "kind": "setHyper", "enabled": true, "key": "capsLock" }))?;
    leaders_ready(&mut nimble)?;
    focus_field(&system, &mut windows, 2)?;
    system.key("CapsLock", true)?;
    let held = system.tap("J").and_then(|()| {
        std::thread::sleep(Duration::from_millis(700));
        let text = windows.field(2)?["text"].clone();
        if text == "x" {
            Ok(())
        } else {
            Err(format!(
                "The field holds {text} while the Hyper key is down."
            ))
        }
    });
    system.key("CapsLock", false)?;
    held?;
    expect_field(&mut windows, 2, "xabcd")?;
    expect_given_back(&mut windows, "the clipboard holds what it did before")?;
    system.tap("Z")?;
    expect_field(&mut windows, 2, "xabzcd")
}

#[cfg(target_os = "linux")]
fn snippet_over_selected_text() -> Result<(), String> {
    let system = System::open()?;
    let (mut nimble, mut windows) = snippet_field(&system)?;
    system.key("Shift", true)?;
    let selected = system.tap("Home");
    system.key("Shift", false)?;
    selected?;
    nimble.leader(json!({ "kind": "pasteSnippet", "name": SNIPPET, "leaveMs": 0 }))?;
    expect_field(&mut windows, 2, "abcd")?;
    expect_given_back(&mut windows, "the clipboard holds what it did before")?;
    system.tap("Z")?;
    expect_field(&mut windows, 2, "abzcd")
}

#[cfg(target_os = "linux")]
fn leader_second_layout() -> Result<(), String> {
    use x11rb::protocol::xkb::Group;

    const Q_ON_A_US_KEYBOARD: u8 = 24;
    let system = System::open()?;
    let layout = KeyboardLayout::set("us,fr")?;
    let mut nimble = Nimble::start()?;
    let mut windows = nimble.open_windows(&system, 2)?;
    let settings = nimble.home().join(".config/nimble/settings.toml");
    let saved = std::fs::read_to_string(&settings).map_err(|error| error.to_string())?;
    let leader = "\n[leaders.layout]\nname = \"Layout menu\"\nhelpMode = \"always\"\ntrigger = { key = \"F2\", mode = \"tap\" }\n\n[leaders.layout.menus]\na = \"French\"\nq = \"English\"\n\n[leaders.layout.keys]\n\"a x\" = { url = \"https://example.com\" }\n\"q x\" = { url = \"https://example.com\" }\n";
    std::fs::write(&settings, saved + leader).map_err(|error| error.to_string())?;
    wait_until("Nimble reads the leader", || {
        let loaded = nimble.leader(json!({ "kind": "load" }))?;
        Ok(loaded.to_string().contains("Layout menu"))
    })?;
    nimble.leader(json!({ "kind": "setHyper", "enabled": true, "key": "capsLock" }))?;
    leaders_ready(&mut nimble)?;
    system.lock_layout(Group::M2)?;
    focus_field(&system, &mut windows, 2)?;
    let press = || {
        system.key_at(Q_ON_A_US_KEYBOARD, true)?;
        system.key_at(Q_ON_A_US_KEYBOARD, false)
    };
    let second_key_of_the_menu = |nimble: &mut Nimble| {
        wait_until("the leader menu opens", || {
            system.tap("F2")?;
            std::thread::sleep(Duration::from_millis(500));
            system.shown(LEADER_MENU)
        })?;
        press()?;
        let inside = wait_until("the menu reads the key on the French layout", || {
            let view = menu_view(nimble)?;
            if view["label"] == "French" {
                Ok(true)
            } else {
                Err(format!("The menu shows {view}."))
            }
        });
        system.tap("Escape")?;
        closed_or_state(&system, nimble)?;
        inside
    };
    press()?;
    expect_field(&mut windows, 2, "a")?;
    system.tap("F10")?;
    press()?;
    expect_field(&mut windows, 2, "aa")?;
    second_key_of_the_menu(&mut nimble)?;
    press()?;
    expect_field(&mut windows, 2, "aaa")?;
    system.tap("CapsLock")?;
    press()?;
    expect_field(&mut windows, 2, "aaaa")?;
    drop(layout);
    let _replaced = KeyboardLayout::set("fr")?;
    leaders_ready(&mut nimble)?;
    second_key_of_the_menu(&mut nimble)?;
    press()?;
    expect_field(&mut windows, 2, "aaaaa")
}

#[cfg(target_os = "linux")]
fn snippet_beside_a_clipboard_manager() -> Result<(), String> {
    const NO_ANSWER_EXPECTED: Duration = Duration::from_secs(2);
    let system = System::open()?;
    let (mut nimble, mut windows) = snippet_field(&system)?;
    let manager = ClipboardManager::start_on_x11(Duration::from_millis(40))?;
    let paste = json!({ "kind": "pasteSnippet", "name": SNIPPET, "leaveMs": 0 });
    for expected in ["xabcd", "xababcdcd", "xabababcdcdcd"] {
        nimble.leader(paste.clone())?;
        expect_field(&mut windows, 2, expected)?;
        expect_given_back(&mut windows, "the clipboard holds what it did before")?;
    }
    system.focus(&title(1))?;
    nimble.leader(paste)?;
    std::thread::sleep(NO_ANSWER_EXPECTED);
    nimble.leader(json!({ "kind": "dismiss" }))?;
    wait_until("the snippet nobody pasted is still copied", || {
        let now = copied(&mut windows)?;
        if now == "abcd" {
            Ok(true)
        } else {
            Err(format!("The clipboard holds {now:?}."))
        }
    })?;
    if manager.times_kept("abcd") != 4 {
        return Err("The clipboard manager didn't read every snippet.".into());
    }
    let field = windows.field(1)?;
    if field["text"] != "" {
        return Err(format!("The text field nobody chose reports {field}."));
    }
    Ok(())
}

fn snippet_new() -> Result<(), String> {
    let system = System::open()?;
    let (mut nimble, _windows) = snippet_field(&system)?;
    if main_window(&mut nimble, "mainWindowShown")? {
        return Err("Nimble's window was already open.".into());
    }
    open_text_menu(&system)?;
    system.tap("S")?;
    expect_snippets(&mut nimble, "", &[SNIPPET_HERE, SNIPPET], SNIPPET_HERE)?;
    system.tap("Q")?;
    system.tap("J")?;
    let new = "New snippet \"qj\"";
    expect_snippets(&mut nimble, "qj", &[new], new)?;
    system.tap("Enter")?;
    closed_or_state(&system, &mut nimble)?;
    wait_until("Nimble's window opens", || {
        main_window(&mut nimble, "mainWindowShown")
    })?;
    wait_until("the page starts a snippet with the name typed", || {
        let page = nimble.request(&json!({ "probe": "mainPage" }))?;
        if page["name"] == "qj" {
            Ok(true)
        } else {
            Err(format!("Nimble shows {page}."))
        }
    })
}

#[cfg(target_os = "linux")]
fn copy(windows: &TestWindows, text: &str) -> Result<(), String> {
    windows.tell(&format!("copy {text}"))
}

#[cfg(target_os = "linux")]
fn copied(windows: &mut TestWindows) -> Result<String, String> {
    Ok(windows.clipboard()?.as_str().unwrap_or_default().to_owned())
}

#[cfg(target_os = "windows")]
fn powershell(script: &str) -> Result<String, String> {
    let output = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|error| error.to_string())?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

#[cfg(target_os = "windows")]
fn copy(_: &TestWindows, text: &str) -> Result<(), String> {
    powershell(&format!("Set-Clipboard -Value '{text}'")).map(|_| ())
}

#[cfg(target_os = "windows")]
fn copied(_: &mut TestWindows) -> Result<String, String> {
    powershell("Get-Clipboard -Raw")
}

fn leader_clicks_keep_focus() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let mut windows = nimble.open_windows(&system, 2)?;
    let bench = nimble.save_bench()?;
    focus_field(&system, &mut windows, 2)?;
    system.tap("A")?;
    expect_field(&mut windows, 2, "a")?;

    open_leader_menu(&system, &mut nimble)?;
    click_choice(&system, &mut nimble, "More choices")?;
    expect_choices(&system, &mut nimble, "Named key")?;
    expect_field(&mut windows, 2, "a")?;
    click_choice(&system, &mut nimble, "Named key")?;
    expect_choices(&system, &mut nimble, "Restore Test Bench")?;
    expect_field(&mut windows, 2, "a")?;
    click_choice(&system, &mut nimble, "Restore Test Bench")?;
    closed_or_state(&system, &mut nimble)?;
    expect_placed(&system, &bench)?;

    focus_field(&system, &mut windows, 2)?;
    system.tap("B")?;
    expect_field(&mut windows, 2, "ab")?;
    open_leader_menu(&system, &mut nimble)?;
    // Far enough from the last click that the two are not a double-click.
    let point = system.client_point(&title(2), FIELD_POINT.0 + 100, FIELD_POINT.1)?;
    system.click(point)?;
    closed_or_state(&system, &mut nimble)?;
    system.tap("C")?;
    expect_field(&mut windows, 2, "abc")
}

fn leader_dismissal_releases_keyboard() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let mut windows = nimble.open_windows(&system, 2)?;
    focus_field(&system, &mut windows, 2)?;
    open_leader_menu(&system, &mut nimble)?;
    system.tap("Escape")?;
    closed_or_state(&system, &mut nimble)?;
    system.tap("A")?;
    expect_field(&mut windows, 2, "a")?;

    open_leader_menu(&system, &mut nimble)?;
    system.focus(&title(1))?;
    closed_or_state(&system, &mut nimble)?;
    focus_field(&system, &mut windows, 1)?;
    system.tap("B")?;
    expect_field(&mut windows, 1, "b")?;

    focus_field(&system, &mut windows, 2)?;
    open_leader_menu(&system, &mut nimble)?;
    system.alt_tab()?;
    closed_or_state(&system, &mut nimble)?;
    wait_until("Alt+Tab reaches the desktop", || {
        Ok(system.focused()? == title(1))
    })?;
    focus_field(&system, &mut windows, 1)?;
    system.tap("C")?;
    expect_field(&mut windows, 1, "bc")
}

#[cfg(target_os = "linux")]
fn leader_held_shortcut() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let mut windows = nimble.open_windows(&system, 2)?;
    leaders_ready(&mut nimble)?;
    focus_field(&system, &mut windows, 2)?;
    let steady = |time: Duration, menu: bool| {
        let end = Instant::now() + time;
        while Instant::now() < end {
            let (focused, shown) = (system.focused()?, system.shown(LEADER_MENU)?);
            if focused != title(2) || shown != menu {
                return Err(format!(
                    "{focused:?} has focus, and the menu is shown: {shown}, not {menu}."
                ));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    };
    for key in ["Control", "Alt", "K"] {
        system.key(key, true)?;
    }
    // Past the first auto-repeat, and past the wait for an app holding the keyboard.
    let held = steady(Duration::from_millis(1500), false);
    for key in ["K", "Alt", "Control"] {
        system.key(key, false)?;
    }
    held?;
    wait_until("the menu opens when the shortcut is released", || {
        system.shown(LEADER_MENU)
    })?;
    steady(Duration::from_millis(700), true)?;
    expect_choices(&system, &mut nimble, "More choices")?;
    system.tap("P")?;
    expect_choices(&system, &mut nimble, "Named key")?;
    system.tap("Escape")?;
    closed_or_state(&system, &mut nimble)?;
    system.tap("A")?;
    expect_field(&mut windows, 2, "a")
}

#[cfg(target_os = "linux")]
fn leader_recorded_shortcut(layout: &str, place: &str, keycode: u8) -> Result<(), String> {
    let system = System::open()?;
    let _layout = KeyboardLayout::set(layout)?;
    let mut nimble = Nimble::start()?;
    let _windows = nimble.open_windows(&system, 2)?;
    let keys = nimble.request(&json!({ "probe": "keyLayout" }))?;
    let name = keys["recorded"][place]
        .as_str()
        .ok_or_else(|| format!("Nimble has no name for {place} on {layout}."))?;
    let mut loaded = nimble.leader(json!({ "kind": "load" }))?;
    let leader = loaded["config"]["leaders"]
        .as_array_mut()
        .and_then(|leaders| leaders.iter_mut().find(|leader| leader["id"] == "shortcut"))
        .ok_or("Nimble lists no shortcut leader.")?;
    leader["trigger"]["key"] = format!("Control+Alt+{name}").into();
    nimble.leader(json!({
        "kind": "saveConfig",
        "config": loaded["config"],
        "basedOn": loaded["revision"],
    }))?;
    leaders_ready(&mut nimble)?;
    system.focus(&title(2))?;
    system.key("Control", true)?;
    system.key("Alt", true)?;
    let pressed = system
        .key_at(keycode, true)
        .and_then(|()| system.key_at(keycode, false));
    system.key("Alt", false)?;
    system.key("Control", false)?;
    pressed?;
    wait_until(
        &format!("the menu opens for the key recorded as {name} on {layout}"),
        || system.shown(LEADER_MENU),
    )?;
    expect_choices(&system, &mut nimble, "More choices")?;
    system.tap("Escape")?;
    closed_or_state(&system, &mut nimble)
}

#[cfg(target_os = "linux")]
fn leader_desktop_shortcuts() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let mut windows = nimble.open_windows(&system, 2)?;
    let no_key_down = |shortcut: &str| {
        wait_until(&format!("{shortcut} leaves no key down"), || {
            let down = system.replayed_keys_down()?;
            if down.is_empty() {
                Ok(true)
            } else {
                Err(format!("The XTEST keyboard still holds keys {down:?}."))
            }
        })
    };
    focus_field(&system, &mut windows, 1)?;
    focus_field(&system, &mut windows, 2)?;
    let before = system.openbox_windows()?;
    open_leader_menu(&system, &mut nimble)?;
    system.alt_tab_before_nimble_reads_it()?;
    closed_or_state(&system, &mut nimble)?;
    wait_until("a fast Alt+Tab reaches the desktop", || {
        Ok(system.focused()? == title(1))
    })?;
    no_key_down("Alt+Tab")?;
    wait_until("the desktop's window switcher closes", || {
        let open: Vec<_> = system
            .openbox_windows()?
            .into_iter()
            .filter(|window| !before.contains(window))
            .collect();
        if open.is_empty() {
            Ok(true)
        } else {
            Err(format!("Openbox still shows {open:x?}."))
        }
    })?;

    focus_field(&system, &mut windows, 2)?;
    open_leader_menu(&system, &mut nimble)?;
    system.tap("Super")?;
    closed_or_state(&system, &mut nimble)?;
    no_key_down("Super")?;
    system.tap("A")?;
    expect_field(&mut windows, 2, "a")
}

#[cfg(target_os = "linux")]
fn leader_idle_limit() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let mut windows = nimble.open_windows(&system, 2)?;
    focus_field(&system, &mut windows, 2)?;
    open_leader_menu(&system, &mut nimble)?;
    wait_within(
        Duration::from_secs(35),
        "the unused menu reaches its X11 idle limit",
        || system.shown(LEADER_MENU).map(|shown| !shown),
    )?;
    system.tap("A")?;
    expect_field(&mut windows, 2, "a")
}

#[cfg(target_os = "windows")]
fn leader_held_shortcut() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let mut windows = nimble.open_windows(&system, 2)?;
    leaders_ready(&mut nimble)?;
    focus_field(&system, &mut windows, 2)?;
    system.key("Control", true)?;
    system.key("Alt", true)?;
    let held = system.hold("K", Duration::from_millis(3000));
    system.key("Alt", false)?;
    system.key("Control", false)?;
    held?;
    expect_choices(&system, &mut nimble, "More choices")?;
    expect_no_mistake(&mut nimble)?;
    system.tap("P")?;
    expect_choices(&system, &mut nimble, "Named key")?;
    system.tap("Escape")?;
    closed_or_state(&system, &mut nimble)?;
    system.tap("A")?;
    expect_field(&mut windows, 2, "a")
}

fn expect_no_mistake(nimble: &mut Nimble) -> Result<(), String> {
    let view = menu_view(nimble)?;
    if view.to_string().contains("No key for") {
        return Err(format!("The menu reports a wrong key. View: {view}."));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn expect_refused(nimble: &mut Nimble, leaders: &[&str], limit: Duration) -> Result<(), String> {
    wait_within(limit, &format!("Nimble warns only on {leaders:?}"), || {
        let status = nimble.leader(json!({ "kind": "status" }))?;
        if status["refused"] == json!(leaders) && status["error"].is_null() == leaders.is_empty() {
            Ok(true)
        } else {
            Err(format!(
                "Refused: {}. Error: {}.",
                status["refused"], status["error"]
            ))
        }
    })
}

#[cfg(target_os = "linux")]
fn expect_leader_opens(system: &System, nimble: &mut Nimble, keys: &[&str]) -> Result<(), String> {
    let mut opened = Ok(());
    for _ in 0..4 {
        for key in keys {
            system.key(key, true)?;
        }
        std::thread::sleep(Duration::from_millis(300));
        for key in keys.iter().rev() {
            system.key(key, false)?;
        }
        opened = wait_within(
            Duration::from_secs(2),
            &format!("{keys:?} opens a leader menu"),
            || system.shown(LEADER_MENU),
        );
        if opened.is_ok() {
            break;
        }
    }
    opened?;
    expect_choices(system, nimble, "More choices")?;
    system.tap("Escape")?;
    closed_or_state(system, nimble)
}

#[cfg(target_os = "linux")]
fn leaders_beside_taken_key() -> Result<(), String> {
    let other_app = System::open()?;
    other_app.take_key(ModMask::default(), "F10")?;
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let mut windows = nimble.open_windows(&system, 2)?;
    focus_field(&system, &mut windows, 2)?;
    let expect_others = |nimble: &mut Nimble, tap: &str| {
        expect_leader_opens(&system, nimble, &[tap])?;
        expect_leader_opens(&system, nimble, &["Control", "Alt", "K"])?;
        expect_refused(nimble, &["hold"], Duration::from_secs(5))
    };
    expect_others(&mut nimble, LEADER_KEY)?;
    for enabled in [true, false] {
        nimble.leader(json!({ "kind": "recordTrigger", "enabled": enabled }))?;
    }
    expect_others(&mut nimble, LEADER_KEY)?;
    let leaders = nimble.home().join(".config/nimble/leaders.toml");
    let edited = std::fs::read_to_string(&leaders)
        .map_err(|error| error.to_string())?
        .replace(&format!("\"{LEADER_KEY}\""), "\"F2\"");
    std::fs::write(&leaders, edited).map_err(|error| error.to_string())?;
    expect_others(&mut nimble, "F2")
}

#[cfg(target_os = "linux")]
fn leader_changes_mode_beside_refused() -> Result<(), String> {
    let other_app = System::open()?;
    other_app.take_key(ModMask::CONTROL | ModMask::M1, "K")?;
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let mut windows = nimble.open_windows(&system, 2)?;
    focus_field(&system, &mut windows, 2)?;
    expect_leader_opens(&system, &mut nimble, &[LEADER_KEY])?;
    for mode in ["shortcut", "tap"] {
        let mut saved = nimble.leader(json!({ "kind": "load" }))?;
        let tapped = saved["config"]["leaders"]
            .as_array_mut()
            .and_then(|leaders| leaders.iter_mut().find(|leader| leader["id"] == "main"))
            .ok_or("The main leader is missing.")?;
        tapped["trigger"]["mode"] = mode.into();
        nimble
            .leader(json!({
                "kind": "saveConfig",
                "config": saved["config"],
                "basedOn": saved["revision"],
            }))
            .map_err(|error| format!("Changing {LEADER_KEY} to {mode} failed. {error}"))?;
        expect_leader_opens(&system, &mut nimble, &[LEADER_KEY])?;
        expect_refused(&mut nimble, &["shortcut"], Duration::from_secs(5))?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn refused_leaders_come_back() -> Result<(), String> {
    let other_app = System::open()?;
    other_app.take_key(ModMask::CONTROL | ModMask::M1, "K")?;
    other_app.take_key(ModMask::default(), "F10")?;
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let mut windows = nimble.open_windows(&system, 2)?;
    focus_field(&system, &mut windows, 2)?;
    expect_refused(&mut nimble, &["hold", "shortcut"], Duration::from_secs(5))?;
    drop(other_app);
    expect_refused(&mut nimble, &[], Duration::from_secs(15))?;
    expect_leader_opens(&system, &mut nimble, &["Control", "Alt", "K"])?;
    expect_leader_opens(&system, &mut nimble, &["F10"])?;
    expect_leader_opens(&system, &mut nimble, &[LEADER_KEY])
}

#[cfg(target_os = "windows")]
fn leader_beside_taken_shortcut() -> Result<(), String> {
    let system = System::open()?;
    let _taken = system.take_shortcut()?;
    let mut nimble = Nimble::start()?;
    let mut windows = nimble.open_windows(&system, 2)?;
    focus_field(&system, &mut windows, 2)?;
    open_leader_menu(&system, &mut nimble)?;
    expect_choices(&system, &mut nimble, "More choices")?;
    system.tap("Escape")?;
    closed_or_state(&system, &mut nimble)?;
    system.tap("A")?;
    expect_field(&mut windows, 2, "a")
}

#[cfg(target_os = "windows")]
fn leader_session_lock() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let mut windows = nimble.open_windows(&system, 2)?;
    focus_field(&system, &mut windows, 2)?;
    open_leader_menu(&system, &mut nimble)?;
    nimble.request(&json!({ "probe": "leaderSessionLock" }))?;
    closed_or_state(&system, &mut nimble)?;
    system.tap("A")?;
    expect_field(&mut windows, 2, "a")?;
    nimble.request(&json!({ "probe": "leaderSessionUnlock" }))?;
    std::thread::sleep(Duration::from_millis(200));
    open_leader_menu(&system, &mut nimble)?;
    system.tap("Escape")?;
    closed_or_state(&system, &mut nimble)
}

/// Cases that press a leader once wait for Nimble to capture its key. Until then
/// the key goes to the app in front.
fn leaders_ready(nimble: &mut Nimble) -> Result<(), String> {
    wait_until("Nimble captures the leader keys", || {
        Ok(nimble.request(&json!({ "probe": "leaderReady" }))? == true)
    })
}

fn open_focused_menu(system: &System, nimble: &mut Nimble) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        system.hold_keyboard(true)?;
        nimble.request(&json!({
            "probe": "leaderRequest",
            "request": { "kind": "open", "leaderId": "main" },
        }))?;
    }
    #[cfg(target_os = "windows")]
    {
        nimble.request(&json!({ "probe": "leaderCaptureUnavailable" }))?;
        system.tap(LEADER_KEY)?;
    }
    wait_until("the leader menu has focus", || match system.focused()? {
        name if name == LEADER_MENU => Ok(true),
        name => Err(format!(
            "{name:?} has focus, and the menu's visibility is {:?}.",
            system.shown(LEADER_MENU)
        )),
    })?;
    #[cfg(target_os = "linux")]
    system.hold_keyboard(false)?;
    expect_choices(system, nimble, "More choices")
}

fn leader_focused_fallback() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let mut windows = nimble.open_windows(&system, 2)?;
    leaders_ready(&mut nimble)?;
    focus_field(&system, &mut windows, 2)?;
    open_focused_menu(&system, &mut nimble)?;
    system.hold("P", Duration::from_millis(800))?;
    expect_choices(&system, &mut nimble, "Named key")?;
    expect_no_mistake(&mut nimble)?;
    #[cfg(target_os = "linux")]
    {
        system.key("Escape", true)?;
        let closed = closed_or_state(&system, &mut nimble);
        system.key("Escape", false)?;
        closed?;
        open_focused_menu(&system, &mut nimble)?;
    }
    system.tap("Escape")?;
    closed_or_state(&system, &mut nimble)?;
    focus_field(&system, &mut windows, 2)?;
    system.tap("A")?;
    expect_field(&mut windows, 2, "a")
}

fn leader_launches_app() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    nimble.open_other_app(&system)?;
    open_leader_menu_over(&system, &mut nimble, OTHER_WINDOW)?;
    expect_choices(&system, &mut nimble, "Launch app")?;
    system.tap("O")?;
    closed_or_state(&system, &mut nimble)?;
    expect_focus(&system, LAUNCHED_WINDOW)
}

fn expect_focus(system: &System, expected: &str) -> Result<(), String> {
    wait_until(&format!("{expected} has focus"), || {
        let name = system.focused()?;
        if name.starts_with(expected) {
            Ok(true)
        } else {
            Err(format!(
                "{name:?} has focus. {expected} is shown: {:?}. The menu is shown: {:?}.",
                system.shown(expected),
                system.shown(LEADER_MENU)
            ))
        }
    })
}

fn leader_opens_new_window() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let _windows = nimble.open_windows(&system, 1)?;
    nimble.open_other_app(&system)?;
    open_leader_menu_over(&system, &mut nimble, OTHER_WINDOW)?;
    expect_choices(&system, &mut nimble, "New window")?;
    system.tap("N")?;
    closed_or_state(&system, &mut nimble)?;
    expect_focus(&system, LAUNCHED_WINDOW)
}

fn leader_switches_bench() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let _windows = nimble.open_windows(&system, 2)?;
    nimble.save_bench()?;
    nimble.open_other_app(&system)?;
    open_leader_menu_over(&system, &mut nimble, OTHER_WINDOW)?;
    expect_choices(&system, &mut nimble, "Switch Bench")?;
    system.tap("W")?;
    closed_or_state(&system, &mut nimble)?;
    expect_focus(&system, &title(1))
}

fn leader_reports_failed_bench() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    let mut windows = nimble.open_windows(&system, 2)?;
    nimble.save_bench()?;
    focus_field(&system, &mut windows, 2)?;
    open_leader_menu(&system, &mut nimble)?;
    expect_choices(&system, &mut nimble, "Broken Bench")?;
    system.tap("D")?;
    wait_until("the menu reports that the Bench cannot start", || {
        let view = menu_view(&mut nimble)?;
        let shown = system.shown(LEADER_MENU)?;
        if shown
            && view["status"]
                .as_str()
                .is_some_and(|text| text.contains("Every item in this Bench is off"))
        {
            Ok(true)
        } else {
            Err(format!("The menu is shown: {shown}. It reports {view}."))
        }
    })?;
    expect_field(&mut windows, 2, "")?;
    system.tap("Escape")?;
    closed_or_state(&system, &mut nimble)?;
    system.tap("A")?;
    expect_field(&mut windows, 2, "a")
}

#[cfg(target_os = "windows")]
fn leader_opens_folder() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start()?;
    std::fs::create_dir_all(opened_folder()).map_err(|error| error.to_string())?;
    nimble.open_other_app(&system)?;
    open_leader_menu_over(&system, &mut nimble, OTHER_WINDOW)?;
    expect_choices(&system, &mut nimble, "Open folder")?;
    system.tap("F")?;
    closed_or_state(&system, &mut nimble)?;
    expect_focus(&system, OPENED_FOLDER)?;
    system.close_focused()
}

// Nimble polls until the window has focus and reports an error if it never sees
// it, so the focus must last before a test moves it elsewhere.
fn expect_lasting_focus(system: &System, title: &str) -> Result<(), String> {
    wait_until(&format!("{title} keeps focus"), || {
        if system.focused()? == title {
            std::thread::sleep(Duration::from_millis(150));
        }
        let active = system.focused()?;
        if active == title {
            Ok(true)
        } else {
            Err(format!("{active:?} has focus."))
        }
    })
}

fn press_app_cut(system: &System, nimble: &mut Nimble, window: &str) -> Result<(), String> {
    open_leader_menu_over(system, nimble, window)?;
    expect_choices(system, nimble, "Launch app")?;
    system.tap("O")?;
    closed_or_state(system, nimble)
}

const SECOND_LAUNCHED_WINDOW: &str = "Launched window 2";

struct CutLaunches<'a>(&'a System);

impl Drop for CutLaunches<'_> {
    fn drop(&mut self) {
        for window in [LAUNCHED_WINDOW, SECOND_LAUNCHED_WINDOW] {
            let _ = self.0.close(window);
        }
    }
}

// A launched window closes by itself after five seconds, so each cut checks.
fn expect_no_launch(system: &System) -> Result<(), String> {
    if system.shown(LAUNCHED_WINDOW)? {
        return Err("Nimble launched a second copy of the app.".into());
    }
    Ok(())
}

fn leader_app_windows() -> Result<(), String> {
    let system = System::open()?;
    let _launches = CutLaunches(&system);
    let mut nimble = Nimble::start()?;
    let windows = nimble.open_windows(&system, 3)?;
    nimble.open_other_app(&system)?;
    let first = title(1);
    let recent = title(2);
    let minimised = title(3);
    leaders_ready(&mut nimble)?;
    // Maximising may focus the window, so it happens before the focus order is set.
    windows.tell("maximise 1")?;
    wait_until("the first window is maximised", || system.maximised(&first))?;

    system.focus(&first)?;
    system.focus(&recent)?;
    press_app_cut(&system, &mut nimble, OTHER_WINDOW)?;
    expect_lasting_focus(&system, &recent)?;
    expect_no_launch(&system)?;

    system.focus(OTHER_WINDOW)?;
    windows.tell("minimise 2")?;
    wait_until("the last used window is manually minimised", || {
        system.minimised(&recent)
    })?;
    system.chord(HELD_CUT_KEY, "A")?;
    expect_lasting_focus(&system, &recent)?;
    expect_no_launch(&system)?;
    if system.minimised(&recent)? || system.shown(LEADER_MENU)? {
        return Err("The held cut did not restore the last used window without a menu.".into());
    }

    windows.tell("minimise 3")?;
    wait_until("the third window is manually minimised", || {
        system.minimised(&minimised)
    })?;
    press_app_cut(&system, &mut nimble, &recent)?;
    wait_until("the cut minimises the app's open windows", || {
        let states = [system.minimised(&first)?, system.minimised(&recent)?];
        if states == [true, true] {
            return Ok(true);
        }
        Err(format!(
            "Minimised: {states:?}. Menu visible: {}. {}",
            system.shown(LEADER_MENU)?,
            system.keyboard_focus()?
        ))
    })?;
    system.chord(HELD_CUT_KEY, "A")?;
    wait_until("the cut restores both windows it minimised", || {
        Ok(!system.minimised(&first)? && !system.minimised(&recent)?)
    })?;
    expect_lasting_focus(&system, &recent)?;
    expect_no_launch(&system)?;
    if !system.minimised(&minimised)? {
        return Err("The cut restored a window that had already been minimised.".into());
    }
    wait_until("each window comes back at its size", || {
        if system.maximised(&first)? && !system.maximised(&recent)? {
            return Ok(true);
        }
        Err(format!(
            "{} {}",
            system.window_state(&first)?,
            system.window_state(&recent)?
        ))
    })?;

    // Bringing one window back by hand, as from the taskbar, ends the hide,
    // so the next cut hides the app again rather than restoring it.
    press_app_cut(&system, &mut nimble, &recent)?;
    wait_until("the cut minimises the app again", || {
        Ok(system.minimised(&first)? && system.minimised(&recent)?)
    })?;
    windows.tell("restore 2")?;
    wait_until("the last used window is restored by hand", || {
        Ok(!system.minimised(&recent)?)
    })?;
    system.focus(&recent)?;
    system.chord(HELD_CUT_KEY, "A")?;
    wait_until("the cut hides the app after a window came back", || {
        if system.minimised(&recent)? {
            return Ok(true);
        }
        Err(format!(
            "{} Menu visible: {}. {}",
            system.window_state(&recent)?,
            system.shown(LEADER_MENU)?,
            system.keyboard_focus()?
        ))
    })?;
    expect_no_launch(&system)?;
    system.chord(HELD_CUT_KEY, "A")?;
    wait_until("the next cut restores the window it hid", || {
        Ok(!system.minimised(&recent)?)
    })?;
    expect_lasting_focus(&system, &recent)?;
    expect_no_launch(&system)?;
    windows.tell("restore 1")?;
    wait_until("the first window is restored by hand", || {
        Ok(!system.minimised(&first)? && system.maximised(&first)?)
    })?;

    let mut settings = nimble.leader(json!({ "kind": "menuSettings" }))?;
    settings["toggleApps"] = json!(false);
    nimble.leader(json!({ "kind": "setMenuSettings", "settings": settings }))?;
    open_leader_menu_over(&system, &mut nimble, &recent)?;
    nimble.leader(json!({ "kind": "run", "leaderId": "main", "keys": ["o"] }))?;
    expect_lasting_focus(&system, &recent)?;
    expect_no_launch(&system)?;
    wait_until("the menu closes without minimising the app", || {
        Ok(!system.shown(LEADER_MENU)?
            && !system.minimised(&first)?
            && !system.minimised(&recent)?)
    })?;
    expect_no_launch(&system)
}

fn leader_app_launch() -> Result<(), String> {
    let system = System::open()?;
    let _launches = CutLaunches(&system);
    let mut nimble = Nimble::start()?;
    nimble.open_other_app(&system)?;
    leaders_ready(&mut nimble)?;
    system.focus(OTHER_WINDOW)?;
    system.chord(HELD_CUT_KEY, "A")?;
    wait_until("the configured app opens", || system.shown(LAUNCHED_WINDOW))?;
    system.close(LAUNCHED_WINDOW)
}

fn leader_app_desktop() -> Result<(), String> {
    let system = System::open()?;
    let _launches = CutLaunches(&system);
    let mut nimble = Nimble::start()?;
    nimble.open_other_app(&system)?;
    leaders_ready(&mut nimble)?;
    // Removing the second desktop needs this window, so it closes afterwards.
    let mut _windows = None;
    let mut desktop = system.virtual_desktop(OTHER_WINDOW)?;
    let result = (|| {
        _windows = Some(nimble.open_windows(&system, 1)?);
        let target = title(1);
        // Each jump starts back on the original desktop; the held leader and
        // the open menu take turns.
        for jump in 1..=5 {
            desktop.return_to_original(&target)?;
            system.focus(OTHER_WINDOW)?;
            if system.is_on_current_desktop(&target)? {
                return Err(format!(
                    "Before jump {jump}, the cut target was already on this virtual desktop."
                ));
            }
            if jump % 2 == 1 {
                system.chord(HELD_CUT_KEY, "A")?;
            } else {
                press_app_cut(&system, &mut nimble, OTHER_WINDOW)?;
            }
            wait_until(
                &format!("jump {jump} switches desktops and focuses the configured window"),
                || {
                    let on_target = system.is_on_current_desktop(&target)?;
                    let on_original = system.is_on_current_desktop(OTHER_WINDOW)?;
                    if on_target
                        && !on_original
                        && !system.cloaked(&target)?
                        && system.focused()? == target
                    {
                        return Ok(true);
                    }
                    Err(format!(
                        "On the target's desktop: {on_target}. On the original desktop: {on_original}. {} Menu visible: {}. {}",
                        system.window_state(&target)?,
                        system.shown(LEADER_MENU)?,
                        system.keyboard_focus()?
                    ))
                },
            )?;
            // Nimble keeps asking for focus until the switch settles, so the next
            // jump waits for that before it leaves this desktop.
            expect_lasting_focus(&system, &target)?;
            expect_no_launch(&system)?;
        }
        Ok(())
    })();
    result.and(desktop.finish())
}

#[cfg(target_os = "windows")]
fn leader_app_arguments() -> Result<(), String> {
    let system = System::open()?;
    let _launches = CutLaunches(&system);
    let mut nimble = Nimble::start()?;
    let _existing = nimble.open_windows(&system, 1)?;
    leaders_ready(&mut nimble)?;
    system.focus(&title(1))?;
    system.chord(HELD_CUT_KEY, "B")?;
    wait_until("the app opens with the cut's window-count argument", || {
        system.shown(SECOND_LAUNCHED_WINDOW)
    })?;
    system.close(SECOND_LAUNCHED_WINDOW)?;
    system.close(LAUNCHED_WINDOW)
}

#[cfg(target_os = "linux")]
fn bar_panels(nimble: &mut Nimble) -> Result<Vec<Value>, String> {
    let state = nimble.request(&json!({ "probe": "barState" }))?;
    Ok(state["panels"].as_array().cloned().unwrap_or_default())
}

#[cfg(target_os = "linux")]
fn x11_bar_inner_edge() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start_with_bar(&[(
        "NIMBLE_TEST_X11_DISPLAYS",
        "TOP=1280x400+0+0 BOTTOM=1280x400+0+400",
    )])?;
    wait_until("both displays show a bar", || {
        let panels = bar_panels(&mut nimble)?;
        Ok(panels.len() == 2 && panels.iter().all(|panel| panel["shown"] == json!(true)))
    })?;
    wait_until("only the top bar reserves its edge", || {
        let panels = bar_panels(&mut nimble)?;
        let find = |id: &str| {
            panels
                .iter()
                .find(|panel| panel["displayId"] == json!(id))
                .cloned()
                .ok_or_else(|| format!("No bar on {id}: {panels:?}"))
        };
        let (top, bottom) = (find("TOP")?, find("BOTTOM")?);
        let top_reserves = top["strut"][2].as_u64().unwrap_or(0) > 0;
        let bottom_leaves = bottom["strut"].is_null() && !bottom["tilingTop"].is_null();
        if top_reserves && bottom_leaves {
            Ok(true)
        } else {
            Err(format!(
                "The top bar must reserve its outer edge and the lower bar leave its inner edge to tiling: {top} {bottom}"
            ))
        }
    })?;
    wait_until("only the outer edge has a strut on the desktop", || {
        let struts = system.struts(BAR);
        if struts.len() == 1 {
            Ok(true)
        } else {
            Err(format!("The bar windows have these struts: {struts:?}"))
        }
    })
}

/// Every kind of display gets Outer rail, whatever the platform reports it as.
#[cfg(any(target_os = "linux", target_os = "windows"))]
const OUTER_RAILS: &str = "[bar.theme]\nid = \"monolith\"\n\n[bar.rules]\nnotched = \"outer-rail\"\nbuiltin = \"outer-rail\"\nexternal = \"outer-rail\"\nultrawide = \"outer-rail\"\n";

/// The struts `_NET_WM_STRUT_PARTIAL` holds: left, right, top, bottom, then
/// the start and end of each along its edge.
#[cfg(target_os = "linux")]
fn strut_side(strut: &Value, side: usize) -> (u64, u64, u64) {
    let at = |index: usize| strut[index].as_u64().unwrap_or(0);
    (at(side), at(4 + 2 * side), at(5 + 2 * side))
}

#[cfg(target_os = "linux")]
fn x11_outer_rails() -> Result<(), String> {
    const LEFT: usize = 0;
    const RIGHT: usize = 1;
    let system = System::open()?;
    let mut nimble = Nimble::start_with_bar_settings(
        OUTER_RAILS,
        &[(
            "NIMBLE_TEST_X11_DISPLAYS",
            "WEST=1280x800+0+0 EAST=1280x800+1280+0",
        )],
    )?;
    wait_until("both displays show a rail", || {
        let panels = bar_panels(&mut nimble)?;
        // Each rail may also show its Workspace tab, which is not a rail.
        let rails = panels
            .iter()
            .filter(|panel| {
                matches!(panel["layout"].as_str(), Some("rail-left" | "rail-right"))
                    && panel["shown"] == json!(true)
            })
            .count();
        if rails == 2 {
            Ok(true)
        } else {
            Err(format!("The displays show these bars: {panels:?}"))
        }
    })?;
    wait_until(
        "each rail reserves the side away from the other display",
        || {
            let panels = bar_panels(&mut nimble)?;
            let find = |id: &str| {
                panels
                    .iter()
                    .find(|panel| panel["displayId"] == json!(id))
                    .cloned()
                    .ok_or_else(|| format!("No bar on {id}: {panels:?}"))
            };
            let (west, east) = (find("WEST")?, find("EAST")?);
            let (west_left, west_from, west_to) = strut_side(&west["strut"], LEFT);
            let (east_right, east_from, east_to) = strut_side(&east["strut"], RIGHT);
            let sides_only =
                strut_side(&west["strut"], RIGHT).0 == 0 && strut_side(&east["strut"], LEFT).0 == 0;
            // A rail runs the display's height and is a rail's width, not a
            // display's.
            let rail =
                |width: u64, from: u64, to: u64| (20..=120).contains(&width) && to > from + 400;
            if west["layout"] == json!("rail-left")
                && east["layout"] == json!("rail-right")
                && rail(west_left, west_from, west_to)
                && east_right > 0
                && rail(east_right, east_from, east_to)
                && sides_only
            {
                Ok(true)
            } else {
                Err(format!(
                    "The west rail must reserve the left edge and the east rail the right edge: {west} {east}"
                ))
            }
        },
    )?;
    wait_until("the desktop holds a strut for each rail", || {
        let struts = system.struts(BAR);
        let sides = |side: usize| struts.iter().filter(|strut| strut[side] > 0).count();
        if sides(LEFT) == 1 && sides(RIGHT) == 1 {
            Ok(true)
        } else {
            Err(format!("The bar windows have these struts: {struts:?}"))
        }
    })?;
    nimble.stop()?;
    wait_until("stopping Nimble gives both sides back", || {
        Ok(system.struts(BAR).is_empty())
    })
}

/// A bar preset file with a full-length bar along the top and a bar fitted
/// to its Workspaces along the bottom. The shipped `top-and-bottom` ID is an
/// old alias for Strip, one bar, so two bars need a file of their own.
#[cfg(target_os = "linux")]
const TWO_BARS: &str = "type = \"bar\"\nname = \"Two bars\"\n\n\
    [[bars]]\nedge = \"top\"\nlength = \"full\"\nthickness = 32\n\
    start = [\"frontApp\"]\nend = [\"clock\"]\n\n\
    [[bars]]\nedge = \"bottom\"\nlength = \"fit\"\nthickness = 52\n\
    centre = [\"workspaces\"]\n";

/// A display shows both bars of a top and bottom preset, each in its own
/// window with its own strut, so tiled windows keep clear of both.
#[cfg(target_os = "linux")]
fn x11_top_and_bottom_bars() -> Result<(), String> {
    const TOP: usize = 2;
    const BOTTOM: usize = 3;
    let system = System::open()?;
    let mut nimble = Nimble::start_with_bar_presets(
        "[bar.theme]\nid = \"two-bars\"\n",
        &[("two-bars", TWO_BARS)],
        &[("NIMBLE_TEST_X11_DISPLAYS", "ONE=1280x800+0+0")],
    )?;
    wait_until("the display shows a top bar and a bottom bar", || {
        let panels = bar_panels(&mut nimble)?;
        let layouts: Vec<_> = panels
            .iter()
            .filter(|panel| panel["displayId"] == json!("ONE") && panel["shown"] == json!(true))
            .map(|panel| panel["layout"].as_str().unwrap_or_default().to_owned())
            .collect();
        if layouts.len() == 2
            && layouts.contains(&"full".to_owned())
            && layouts.contains(&"bottom".to_owned())
        {
            Ok(true)
        } else {
            Err(format!("The display shows these bars: {panels:?}"))
        }
    })?;
    wait_until("the desktop holds a strut for each bar", || {
        let struts = system.struts(BAR);
        let sides = |side: usize| struts.iter().filter(|strut| strut[side] > 0).count();
        if sides(TOP) == 1 && sides(BOTTOM) == 1 {
            Ok(true)
        } else {
            Err(format!("The bar windows have these struts: {struts:?}"))
        }
    })?;
    nimble.stop()?;
    wait_until("stopping Nimble gives both edges back", || {
        Ok(system.struts(BAR).is_empty())
    })
}

#[cfg(target_os = "linux")]
fn bar_like(nimble: &mut Nimble, layout: &str) -> Result<Value, String> {
    let mut found = Value::Null;
    wait_until(&format!("the {layout} bar shows"), || {
        let panels = bar_panels(nimble)?;
        match panels.iter().find(|panel| {
            (panel["layout"] == layout || panel["displayId"] == layout)
                && panel["shown"] == json!(true)
        }) {
            Some(panel) => {
                found = panel.clone();
                Ok(true)
            }
            None => Err(format!("The bars are {panels:?}")),
        }
    })?;
    Ok(found)
}

#[cfg(target_os = "linux")]
fn part_at(
    nimble: &mut Nimble,
    layout: &str,
    selector: &str,
) -> Result<((i32, i32), bool), String> {
    let bar = bar_like(nimble, layout)?;
    let at = nimble.request(&json!({
        "probe": "barPoint",
        "label": bar["label"],
        "selector": selector,
    }))?;
    let (Some([left, top, right, bottom]), Some(x), Some(y)) =
        (rect_of(&bar["window"]), at["x"].as_f64(), at["y"].as_f64())
    else {
        return Err(format!("{selector} is at {at} in {bar}"));
    };
    if at["moving"] != json!(false) || at["page"] != json!([right - left, bottom - top]) {
        return Err(format!("{selector} is still settling at {at} in {bar}"));
    }
    let found = (
        left + (x * f64::from(right - left)) as i32,
        top + (y * f64::from(bottom - top)) as i32,
    );
    let inside = bar["hits"]
        .as_array()
        .is_some_and(|hits| hits.iter().filter_map(rect_of).any(|hit| holds(hit, found)));
    if !inside {
        return Err(format!("{selector} at {found:?} takes no clicks in {bar}"));
    }
    Ok((found, at["hovered"] == json!(true)))
}

#[cfg(target_os = "linux")]
fn part_point(nimble: &mut Nimble, layout: &str, selector: &str) -> Result<(i32, i32), String> {
    let mut point = (0, 0);
    wait_until(&format!("the {layout} bar shows {selector}"), || {
        point = part_at(nimble, layout, selector)?.0;
        Ok(true)
    })?;
    Ok(point)
}

#[cfg(target_os = "linux")]
fn part_gone(nimble: &mut Nimble, layout: &str, selector: &str) -> Result<(), String> {
    wait_until(&format!("the {layout} bar drops {selector}"), || {
        let bar = bar_like(nimble, layout)?;
        let at = nimble.request(&json!({
            "probe": "barPoint",
            "label": bar["label"],
            "selector": selector,
        }))?;
        Ok(at.is_null())
    })
}

#[cfg(target_os = "linux")]
fn rest_on(
    system: &System,
    nimble: &mut Nimble,
    layout: &str,
    selector: &str,
) -> Result<(i32, i32), String> {
    let mut resting = None;
    wait_until(&format!("the pointer rests on {selector}"), || {
        let (point, hovered) = part_at(nimble, layout, selector)?;
        if hovered && resting == Some(point) {
            return Ok(true);
        }
        if resting != Some(point) {
            system.point_at((point.0, point.1 + 1))?;
            system.point_at(point)?;
            resting = Some(point);
        }
        Err(format!("{selector} at {point:?} does not see the pointer."))
    })?;
    resting.ok_or_else(|| format!("{selector} has no place."))
}

#[cfg(target_os = "linux")]
fn click_part(
    system: &System,
    nimble: &mut Nimble,
    layout: &str,
    selector: &str,
) -> Result<(i32, i32), String> {
    let point = rest_on(system, nimble, layout, selector)?;
    system.click(point)?;
    Ok(point)
}

#[cfg(target_os = "linux")]
fn set_bar_layout(nimble: &Nimble, display: &str, layout: &str) -> Result<(), String> {
    let settings = nimble.settings_path();
    let current = std::fs::read_to_string(&settings).map_err(|error| error.to_string())?;
    let next = nimble_lib::test_build::bar_layout_settings(&current, display, layout)?;
    std::fs::write(&settings, next).map_err(|error| error.to_string())
}

#[cfg(target_os = "linux")]
fn holds([left, top, right, bottom]: [i32; 4], (x, y): (i32, i32)) -> bool {
    x >= left && x < right && y >= top && y < bottom
}

#[cfg(target_os = "linux")]
fn click_workspace(
    system: &System,
    nimble: &mut Nimble,
    layout: &str,
    selector: &str,
    what: &str,
    done: impl Fn() -> Result<bool, String>,
) -> Result<(), String> {
    let point = click_part(system, nimble, layout, selector)?;
    wait_until(what, done).map_err(|error| {
        let page = bar_like(nimble, layout).and_then(|bar| {
            nimble.request(&json!({
                "probe": "barPoint",
                "label": bar["label"],
                "selector": selector,
            }))
        });
        format!(
            "{error} {selector} was clicked at {point:?}. The page saw {page:?}. {:?} has focus. The bar state is {:?}.",
            system.focused(),
            nimble.request(&json!({ "probe": "barState" }))
        )
    })
}

#[cfg(target_os = "linux")]
const FIRST_WORKSPACE: &str = "[aria-label='Workspace 1']:not([aria-current])";
#[cfg(target_os = "linux")]
const SECOND_WORKSPACE: &str = "[aria-label='Workspace 2']:not([aria-current])";

#[cfg(target_os = "linux")]
fn x11_bar_workspaces() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start_managed_with_bar()?;
    let _windows = nimble.open_windows(&system, 2)?;
    wait_until("two windows share the display in Tiles", || {
        Ok(tiled(&system)?.is_some())
    })?;

    bar_painted(&system, &mut nimble, "capsules")?;
    click_workspace(
        &system,
        &mut nimble,
        "capsules",
        SECOND_WORKSPACE,
        "clicking Workspace 2 hides the windows in Workspace 1",
        || Ok(!shown(&system, 1)? && !shown(&system, 2)?),
    )?;
    click_workspace(
        &system,
        &mut nimble,
        "capsules",
        FIRST_WORKSPACE,
        "clicking Workspace 1 brings its windows back",
        || Ok(shown(&system, 1)? && shown(&system, 2)?),
    )?;

    nimble.cli(&["status"])?;
    wait_until("an app has the keyboard again", || {
        let keys = system.typing_in()?;
        Ok(keys == system.focused()? && (keys == title(1) || keys == title(2)))
    })?;
    nimble.request(&json!({ "probe": "barOpenPanel", "panel": "overview" }))?;
    click_workspace(
        &system,
        &mut nimble,
        "capsules",
        ".bar-overview-layout-options button[value='accordion']",
        "Accordion in the Overview stacks the windows",
        || Ok(tiled(&system)?.is_none()),
    )?;
    click_workspace(
        &system,
        &mut nimble,
        "capsules",
        ".bar-overview-layout-options button[value='tiles']",
        "Tiles in the Overview puts them side by side again",
        || Ok(tiled(&system)?.is_some()),
    )?;
    nimble.request(&json!({ "probe": "barClosePanel" }))?;
    wait_until("the Overview closes", || {
        Ok(bar_panel(&mut nimble)?.is_null())
    })?;

    system.focus(&title(1))?;
    rest_on(&system, &mut nimble, "capsules", CLOCK)?;
    wait_until("resting on the clock opens its panel", || {
        Ok(bar_panel(&mut nimble)? == json!("clock"))
    })?;
    part_point(&mut nimble, "capsules", CLOCK_PANEL)?;
    expect_keys(
        &system,
        &title(1),
        "a panel opened by resting on it leaves the keyboard with the app",
    )?;
    click_part(&system, &mut nimble, "capsules", CLOCK)?;
    expect_keys(&system, BAR, "clicking the clock pins its panel")?;
    part_point(&mut nimble, "capsules", CLOCK_PANEL)?;
    let [first, second] = tiled(&system)?.ok_or("The windows are not tiled.")?;
    let towards = if first.x < second.x { "right" } else { "left" };
    nimble.cli(&["focus", towards])?;
    expect_returned(&system, &mut nimble, &title(2), "a window shortcut")?;
    nimble.cli(&["bar-panel", "clock"])?;
    part_point(&mut nimble, "capsules", CLOCK_PANEL)?;
    expect_keys(&system, BAR, "the clock shortcut opens a keyboard panel")?;
    system.focus(&title(2))?;
    part_gone(&mut nimble, "capsules", CLOCK_PANEL)?;
    nimble.cli(&["bar-focus"])?;
    expect_keys(&system, BAR, "the bar takes the keyboard when asked")?;
    part_point(&mut nimble, "capsules", ".bar-slot:focus")?;
    system.focus(&title(1))?;
    expect_keys(&system, &title(1), "switching to an app takes the keyboard")?;
    let app = system.watch(&title(1))?;
    part_gone(&mut nimble, "capsules", ".bar-slot:focus")?;
    let seen = app.seen()?;
    if seen.lost_focus > 0 {
        return Err(format!("The bar took the keyboard back: {seen:?}"));
    }

    let height = |nimble: &mut Nimble| -> Result<i32, String> {
        let bar = bar_like(nimble, "capsules")?;
        rect_of(&bar["window"])
            .map(|[_, top, _, bottom]| bottom - top)
            .ok_or_else(|| format!("The bar has no window: {bar}"))
    };
    let resting = height(&mut nimble)?;
    nimble.request(&json!({ "probe": "barExpand", "expanded": true }))?;
    wait_until("the bar grows for Bench progress", || {
        Ok(height(&mut nimble)? > resting)
    })?;
    nimble.request(&json!({ "probe": "barExpand", "expanded": false }))?;
    wait_until("the bar shrinks after Bench progress", || {
        Ok(height(&mut nimble)? == resting)
    })
}

#[cfg(target_os = "linux")]
fn x11_side_bar_workspaces() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start_managed_with_bar()?;
    let _windows = nimble.open_windows(&system, 1)?;
    let display = bar_like(&mut nimble, "capsules")?["displayId"]
        .as_str()
        .ok_or("The bar names no display.")?
        .to_owned();
    set_bar_layout(&nimble, &display, "rail-left")?;
    bar_painted(&system, &mut nimble, "rail-left")?;
    click_workspace(
        &system,
        &mut nimble,
        "rail-left",
        SECOND_WORKSPACE,
        "clicking Workspace 2 down the side hides Workspace 1",
        || Ok(!shown(&system, 1)?),
    )?;
    click_workspace(
        &system,
        &mut nimble,
        "rail-left",
        FIRST_WORKSPACE,
        "clicking Workspace 1 down the side brings it back",
        || shown(&system, 1),
    )
}

#[cfg(target_os = "linux")]
fn x11_bar_scrolling() -> Result<(), String> {
    const TILES: &str = ".bar-overview-layout-options button[value='tiles']";
    const SCROLLING: &str = ".bar-overview-layout-options button[value='scrolling']";
    let pressed = |button: &str| format!("{button}[aria-pressed='true']");
    let tile = |place: &str| {
        format!(".bar-overview-card[aria-current] .bar-overview-silhouette rect:{place}")
    };
    let system = System::open()?;
    wait_until("windows from earlier cases close", || {
        Ok(system.window_count() == 0)
    })?;
    let mut nimble = Nimble::start_managed_scrolling_with_bar()?;
    let _windows = nimble.open_windows(&system, 4)?;
    scrolling::manages_four(&nimble)?;
    bar_painted(&system, &mut nimble, "capsules")?;
    let area = nimble.work_area()?;
    scrolling::focus_centred(&system, area, TOLERANCE)?;
    let strip = scrolling::Strip {
        system: &system,
        area,
        order: scrolling::strip_order(&system, &nimble)?,
        amount: 12,
        tolerance: TOLERANCE,
    };
    strip.expect(3, "the last window is centred below the bar")?;
    scrolling::scroll(&system, &nimble, "left")?;
    scrolling::scroll(&system, &nimble, "left")?;
    strip.expect(1, "the second window is centred, with one on each side")?;
    wait_until("the bar counts the four windows", || {
        let rows = nimble.request(&json!({ "probe": "barState" }))?["workspaces"].clone();
        if rows[0]["windows"] == 4 && rows[0]["showing"] == json!(true) && rows[1]["windows"] == 0 {
            Ok(true)
        } else {
            Err(format!("The rows are {rows}."))
        }
    })?;

    nimble.request(&json!({ "probe": "barOpenPanel", "panel": "overview" }))?;
    part_point(&mut nimble, "capsules", &pressed(SCROLLING))?;
    // Scrolling draws three columns running off the edge, whatever the count.
    part_point(&mut nimble, "capsules", &tile("nth-child(3)"))?;
    part_gone(&mut nimble, "capsules", &tile("nth-child(4)"))?;

    let overlapping = |system: &System| -> Result<bool, String> {
        let frames = [1, 2, 3, 4].map(|number| require(system, number));
        for (index, first) in frames.iter().enumerate() {
            for second in &frames[index + 1..] {
                let (first, second) = (first.clone()?, second.clone()?);
                if first.x < second.x + second.width
                    && second.x < first.x + first.width
                    && first.y < second.y + second.height
                    && second.y < first.y + first.height
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    };
    click_workspace(
        &system,
        &mut nimble,
        "capsules",
        TILES,
        "Tiles in the Overview lays the windows side by side",
        || Ok(!overlapping(&system)?),
    )?;
    part_point(&mut nimble, "capsules", &pressed(TILES))?;
    part_point(&mut nimble, "capsules", &tile("nth-child(4)"))?;
    click_workspace(
        &system,
        &mut nimble,
        "capsules",
        SCROLLING,
        "Scrolling in the Overview brings the strip back",
        || overlapping(&system),
    )?;
    part_point(&mut nimble, "capsules", &pressed(SCROLLING))?;
    part_gone(&mut nimble, "capsules", &tile("nth-child(4)"))
}

#[cfg(target_os = "linux")]
fn x11_overview_after_switch() -> Result<(), String> {
    const HELD: Duration = Duration::from_millis(700);
    const DELAYS: [u64; 6] = [0, 20, 50, 100, 200, 400];
    let system = System::open()?;
    let mut nimble = Nimble::start_managed_with_bar()?;
    let _windows = nimble.open_windows(&system, 2)?;
    wait_until("two windows share the display in Tiles", || {
        Ok(tiled(&system)?.is_some())
    })?;
    bar_painted(&system, &mut nimble, "capsules")?;
    system.focus(&title(2))?;
    nimble.cli(&["workspace-send", "2"])?;
    wait_until("the sent window is hidden", || {
        Ok(!shown(&system, 2)? && shown(&system, 1)?)
    })?;
    let rounds = [false, true]
        .into_iter()
        .flat_map(|clicked| DELAYS.into_iter().map(move |delay| (clicked, delay)));
    for (round, (clicked, delay)) in rounds.enumerate() {
        let (workspace, selector, there, away) = if round % 2 == 0 {
            ("2", SECOND_WORKSPACE, 2, 1)
        } else {
            ("1", FIRST_WORKSPACE, 1, 2)
        };
        let how = if clicked {
            click_part(&system, &mut nimble, "capsules", selector)?;
            "a click on"
        } else {
            nimble.cli(&["workspace-switch", workspace])?;
            "a command for"
        };
        std::thread::sleep(Duration::from_millis(delay));
        nimble.request(&json!({ "probe": "barOpenPanel", "panel": "overview" }))?;
        let opened = Instant::now();
        while opened.elapsed() < HELD {
            let panel = bar_panel(&mut nimble)?;
            if panel != json!("overview") {
                return Err(format!(
                    "The Overview opened {delay} ms after {how} Workspace {workspace} closed again after {:?}: the panel is {panel}. {}",
                    opened.elapsed(),
                    system.keyboard_focus()?
                ));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        expect_keys(&system, BAR, "the Overview keeps the keyboard")?;
        wait_until(&format!("Workspace {workspace} shows"), || {
            Ok(shown(&system, there)? && !shown(&system, away)?)
        })?;
        // Left on the bar, the pointer would open the Overview on hover, and
        // the page closing that one would close the next round's as well.
        let window = require(&system, there)?;
        system.point_at((
            window.x + window.width / 2,
            window.y + window.height * 3 / 4,
        ))?;
        nimble.request(&json!({ "probe": "barClosePanel" }))?;
        wait_until("the Overview closes when asked", || {
            Ok(bar_panel(&mut nimble)?.is_null())
        })?;
        expect_keys(
            &system,
            &title(there),
            "closing the Overview gives the keyboard to the Workspace's window",
        )?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
const TEAMS_PANEL: &str = ".bar-panel[data-panel='teams']";

#[cfg(target_os = "linux")]
fn x11_open_teams() -> Result<(), String> {
    let system = System::open()?;
    let mut nimble = Nimble::start_managed_with_bar()?;
    let display = bar_like(&mut nimble, "capsules")?["displayId"].to_string();
    let settings = nimble.settings_path();
    let current = std::fs::read_to_string(&settings).map_err(|error| error.to_string())?;
    let teams =
        format!("{current}\n[settings.bar.displays.{display}]\nwidgets = [{{ id = \"teams\" }}]\n");
    std::fs::write(&settings, teams).map_err(|error| error.to_string())?;
    part_point(&mut nimble, "capsules", ".bar-teams")?;

    let teams = nimble.open_teams(&system)?;
    nimble.open_other_app(&system)?;
    let open_teams = |nimble: &mut Nimble, what: &str| -> Result<(), String> {
        system.focus(OTHER_WINDOW)?;
        expect_lasting_focus(&system, OTHER_WINDOW)?;
        nimble.cli(&["bar-panel", "teams"])?;
        part_point(nimble, "capsules", TEAMS_PANEL)?;
        expect_keys(&system, BAR, "the Teams panel takes the keyboard")?;
        click_part(&system, nimble, "capsules", ".bar-teams-open")?;
        expect_returned(&system, nimble, TEAMS_WINDOW, what)?;
        wait_until("Teams is in front of the other window", || {
            let front = system.stacking()?;
            let apps = [TEAMS_WINDOW, OTHER_WINDOW];
            let first = front.iter().find(|window| apps.contains(&window.as_str()));
            if first.is_some_and(|window| window == TEAMS_WINDOW) {
                Ok(true)
            } else {
                Err(format!("The windows are {front:?}."))
            }
        })?;
        expect_lasting_focus(&system, TEAMS_WINDOW)
    };
    open_teams(&mut nimble, "Open Teams over a covered window")?;

    nimble.cli(&["workspace-send-and-follow", "2"])?;
    expect_workspace(&system, &nimble, "2", &[TEAMS_WINDOW], &[OTHER_WINDOW])?;
    teams.tell("minimise 1")?;
    wait_until("you minimised Teams", || system.minimised(TEAMS_WINDOW))?;
    nimble.cli(&["workspace-switch", "1"])?;
    expect_workspace(&system, &nimble, "1", &[OTHER_WINDOW], &[TEAMS_WINDOW])?;
    open_teams(&mut nimble, "Open Teams on another Workspace")?;
    expect_workspace(&system, &nimble, "2", &[TEAMS_WINDOW], &[OTHER_WINDOW])
}

#[cfg(target_os = "linux")]
fn x11_bar_click_beside_panel() -> Result<(), String> {
    const CLEAR: i32 = 16;
    let system = System::open()?;
    let mut nimble = Nimble::start_managed_with_bar()?;
    let _windows = nimble.open_windows(&system, 2)?;
    wait_until("two windows share the display in Tiles", || {
        Ok(tiled(&system)?.is_some())
    })?;
    bar_painted(&system, &mut nimble, "capsules")?;
    let (first, second) = (title(1), title(2));
    system.focus(&first)?;
    open_clicked_clock(&system, &mut nimble, "capsules")?;

    let bar = bar_like(&mut nimble, "capsules")?;
    let window = rect_of(&bar["window"]).ok_or_else(|| format!("The bar has no window: {bar}"))?;
    let hits: Vec<[i32; 4]> = bar["hits"]
        .as_array()
        .map(|hits| hits.iter().filter_map(rect_of).collect())
        .unwrap_or_default();
    let behind = require(&system, 2)?;
    let app = [
        behind.x + CLEAR,
        behind.y + CLEAR,
        behind.x + behind.width - CLEAR,
        behind.y + behind.height - CLEAR,
    ];
    let near_a_hit = |(x, y): (i32, i32)| {
        hits.iter().any(|[left, top, right, bottom]| {
            holds(
                [left - CLEAR, top - CLEAR, right + CLEAR, bottom + CLEAR],
                (x, y),
            )
        })
    };
    let beside = (window[1]..window[3])
        .step_by(4)
        .flat_map(|y| (window[0]..window[2]).step_by(4).map(move |x| (x, y)))
        .find(|point| holds(app, *point) && !near_a_hit(*point))
        .ok_or_else(|| {
            format!(
                "No part of the bar's window beside its panel covers {second}: {bar}, {behind:?}."
            )
        })?;
    wait_until(
        &format!("{second} shows at {beside:?}, beside the panel"),
        || {
            let pixel = system.capture()?.pixel(beside.0, beside.1);
            if pixel.is_some_and(|colour| colour.iter().any(|channel| *channel > 40)) {
                Ok(true)
            } else {
                Err(format!("The bar's window paints {pixel:?} over it."))
            }
        },
    )?;
    system.click(beside)?;
    expect_returned(
        &system,
        &mut nimble,
        &second,
        &format!("clicking {second} at {beside:?}, inside the bar's window but beside its panel,"),
    )
}
