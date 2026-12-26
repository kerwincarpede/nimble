use tauri::{Runtime, WebviewWindow};

#[cfg(target_os = "macos")]
static PANEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn is_panel() -> bool {
    #[cfg(target_os = "macos")]
    {
        PANEL.load(std::sync::atomic::Ordering::SeqCst)
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

#[cfg(target_os = "macos")]
static VEILED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn reveal<R: Runtime>(overlay: &WebviewWindow<R>, revealed: bool) {
    #[cfg(target_os = "macos")]
    if is_panel() {
        use std::sync::atomic::Ordering::SeqCst;
        let window = overlay.clone();
        if !revealed {
            VEILED.fetch_add(1, SeqCst);
            let _ = overlay.run_on_main_thread(move || macos::set_alpha(&window, 0.0));
            return;
        }
        let veiled = VEILED.load(SeqCst);
        let _ = overlay.with_webview(move |webview| {
            macos::after_drawing(webview.inner().cast(), move || {
                if VEILED.load(SeqCst) == veiled {
                    macos::set_alpha(&window, 1.0);
                }
            });
        });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (overlay, revealed);
}

#[cfg(target_os = "macos")]
pub fn convert<R: Runtime>(overlay: &WebviewWindow<R>) {
    let _ = overlay.set_focusable(true);
    if let Ok(window) = overlay.ns_window()
        && !window.is_null()
    {
        let converted = unsafe { macos::convert(window.cast()) };
        PANEL.store(converted, std::sync::atomic::Ordering::SeqCst);
    }
}

#[cfg(target_os = "linux")]
static LAYER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the menu is a Wayland layer surface, which the compositor places.
pub fn is_layer() -> bool {
    #[cfg(target_os = "linux")]
    {
        LAYER.load(std::sync::atomic::Ordering::SeqCst)
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// On Wayland the menu becomes a layer-shell overlay before it first shows.
/// Without the library or protocol it stays an ordinary window.
#[cfg(target_os = "linux")]
pub fn convert<R: Runtime>(overlay: &WebviewWindow<R>) {
    use crate::layer_shell::{Role, plan, setup};
    if crate::layer_shell::available().is_err() {
        return;
    }
    let window = overlay.clone();
    let _ = overlay.run_on_main_thread(move || {
        if let Ok(gtk) = window.gtk_window() {
            let layered = setup(&gtk, plan(Role::Menu), None);
            LAYER.store(layered, std::sync::atomic::Ordering::SeqCst);
        }
    });
}

#[cfg(target_os = "linux")]
const CLICK_AWAY: &str = "leader";

/// Hands the keyboard to the open menu, and back when it closes, so the app
/// underneath keeps focus.
pub fn take_keyboard<R: Runtime>(overlay: &WebviewWindow<R>, open: bool) {
    #[cfg(target_os = "linux")]
    if is_layer() {
        use crate::layer_shell::{Role, keyboard_while, set_keyboard};
        use tauri::Manager;
        let window = overlay.clone();
        let app = overlay.app_handle().clone();
        let _ = overlay.run_on_main_thread(move || {
            if let Ok(gtk) = window.gtk_window() {
                set_keyboard(&gtk, keyboard_while(Role::Menu, open));
                if open {
                    let menu = crate::layer_shell::plan(Role::Menu);
                    crate::layer_shell::map_then_settle(&gtk, menu.anchors, menu.exclusive_zone);
                }
            }
            // Clicks outside a layer surface never reach Nimble, so a
            // transparent surface under the menu catches them.
            if open {
                // The Overlay layer keeps it above fullscreen apps; the menu, shown
                // after it, stacks above it.
                // One per display, so a click on any display closes it.
                crate::layer_shell::show_click_away_everywhere(
                    CLICK_AWAY,
                    crate::layer_shell::Layer::Overlay,
                    move || super::dismiss(&app),
                );
            } else {
                crate::layer_shell::hide_click_away_everywhere(CLICK_AWAY);
            }
        });
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (overlay, open);
}

pub fn fades_without_keys() -> bool {
    is_panel() || is_layer()
}

pub fn hand_back<R: Runtime>(overlay: &WebviewWindow<R>) {
    take_keyboard(overlay, false);
    #[cfg(target_os = "macos")]
    if is_panel() {
        macos::resign_key(overlay);
    }
}

#[cfg(target_os = "windows")]
pub fn convert<R: Runtime>(overlay: &WebviewWindow<R>) {
    windows::guard_mouse_activation(overlay);
}

#[cfg(target_os = "windows")]
pub fn show_non_activating<R: Runtime>(overlay: &WebviewWindow<R>) -> bool {
    windows::show_non_activating(overlay)
}

pub fn hide<R: Runtime>(overlay: &WebviewWindow<R>) {
    take_keyboard(overlay, false);
    #[cfg(target_os = "windows")]
    windows::hide_non_activating(overlay);
    let _ = overlay.hide();
}

#[cfg(target_os = "windows")]
mod windows {
    use tauri::{Runtime, WebviewWindow};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongW, HWND_TOPMOST, MA_NOACTIVATE, SW_HIDE, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WM_MOUSEACTIVATE,
        WS_EX_NOACTIVATE,
    };

    pub(super) fn guard_mouse_activation<R: Runtime>(overlay: &WebviewWindow<R>) {
        if let Ok(window) = overlay.hwnd() {
            unsafe {
                let _ = SetWindowSubclass(HWND(window.0), Some(mouse_activation), 1, 0);
            }
        }
    }

    pub(super) fn show_non_activating<R: Runtime>(overlay: &WebviewWindow<R>) -> bool {
        overlay.hwnd().is_ok_and(|window| unsafe {
            SetWindowPos(
                HWND(window.0),
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
            .is_ok()
        })
    }

    pub(super) fn hide_non_activating<R: Runtime>(overlay: &WebviewWindow<R>) {
        if let Ok(window) = overlay.hwnd()
            && no_activate(HWND(window.0))
        {
            unsafe {
                let _ = ShowWindow(HWND(window.0), SW_HIDE);
            }
        }
    }

    fn no_activate(window: HWND) -> bool {
        unsafe { (GetWindowLongW(window, GWL_EXSTYLE) as u32) & WS_EX_NOACTIVATE.0 != 0 }
    }

    unsafe extern "system" fn mouse_activation(
        window: HWND,
        message: u32,
        parameter: WPARAM,
        details: LPARAM,
        _: usize,
        _: usize,
    ) -> LRESULT {
        if message == WM_MOUSEACTIVATE && no_activate(window) {
            LRESULT(MA_NOACTIVATE as isize)
        } else {
            unsafe { DefSubclassProc(window, message, parameter, details) }
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) use macos::{create_highlight_panel, is_click_through, keep_app_inactive, swappable};

#[cfg(target_os = "macos")]
pub fn convert_click_through<R: Runtime>(overlay: &WebviewWindow<R>) -> bool {
    match overlay.ns_window() {
        Ok(window) if !window.is_null() => unsafe { macos::convert_click_through(window.cast()) },
        _ => false,
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::collections::BTreeSet;
    use std::sync::{Mutex, PoisonError};

    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, NSObject};
    use objc2::{ClassType, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSBackingStoreType, NSPanel, NSResponder, NSScreen, NSWindow, NSWindowCollectionBehavior,
        NSWindowStyleMask,
    };
    use objc2_foundation::{NSObjectProtocol, NSRect};

    define_class!(
        #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "NimbleLeaderPanel"]
        struct LeaderPanel;

        impl LeaderPanel {
            #[unsafe(method(canBecomeKeyWindow))]
            fn can_become_key_window(&self) -> bool {
                true
            }

            #[unsafe(method(canBecomeMainWindow))]
            fn can_become_main_window(&self) -> bool {
                false
            }
        }
    );

    define_class!(
        #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "NimbleHighlightPanel"]
        struct HighlightPanel;

        impl HighlightPanel {
            #[unsafe(method(canBecomeKeyWindow))]
            fn can_become_key_window(&self) -> bool {
                false
            }

            #[unsafe(method(canBecomeMainWindow))]
            fn can_become_main_window(&self) -> bool {
                false
            }

            #[unsafe(method(constrainFrameRect:toScreen:))]
            fn constrain_frame_rect(&self, frame: NSRect, _screen: Option<&NSScreen>) -> NSRect {
                frame
            }
        }
    );

    pub(super) fn click_through_behavior(
        current: NSWindowCollectionBehavior,
    ) -> NSWindowCollectionBehavior {
        (current
            - NSWindowCollectionBehavior::MoveToActiveSpace
            - NSWindowCollectionBehavior::Managed
            - NSWindowCollectionBehavior::Stationary)
            | NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::Transient
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::IgnoresCycle
    }

    pub(crate) fn keep_app_inactive(window: &NSWindow) {
        window.setCanHide(false);
        window.setStyleMask(window.styleMask() | NSWindowStyleMask::NonactivatingPanel);
        if window.respondsToSelector(sel!(_setPreventsActivation:)) {
            let _: () = unsafe { msg_send![window, _setPreventsActivation: true] };
        }
    }

    static CLICK_THROUGH: Mutex<BTreeSet<isize>> = Mutex::new(BTreeSet::new());

    fn let_clicks_through(window: &NSWindow) {
        window.setIgnoresMouseEvents(true);
        CLICK_THROUGH
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(window.windowNumber());
    }

    pub(crate) fn is_click_through(number: i64) -> bool {
        isize::try_from(number).is_ok_and(|number| {
            CLICK_THROUGH
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .contains(&number)
        })
    }

    pub(crate) fn create_highlight_panel(
        mtm: MainThreadMarker,
        frame: NSRect,
    ) -> Retained<NSWindow> {
        let alloc = HighlightPanel::alloc(mtm);
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let panel: Retained<HighlightPanel> = unsafe {
            msg_send![
                alloc,
                initWithContentRect: frame,
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: false,
            ]
        };
        let window: Retained<NSWindow> = Retained::into_super(Retained::into_super(panel));
        keep_app_inactive(&window);
        window.setCollectionBehavior(click_through_behavior(window.collectionBehavior()));
        window.setHidesOnDeactivate(false);
        let_clicks_through(&window);
        window.setOpaque(false);
        window.setHasShadow(false);
        window.setLevel(3);
        if let Some(color_cls) = AnyClass::get(c"NSColor") {
            let clear: *mut AnyObject = unsafe { msg_send![color_cls, clearColor] };
            if !clear.is_null() {
                let _: () = unsafe { msg_send![&*window, setBackgroundColor: clear] };
            }
        }
        window
    }

    pub(super) unsafe fn convert_click_through(window: *mut NSWindow) -> bool {
        let window = unsafe { &*window };
        let object: &AnyObject = window.as_ref();
        if !swappable(object.class(), HighlightPanel::class(), NSWindow::class()) {
            return false;
        }
        let object: *const AnyObject = object;
        unsafe { objc2::ffi::object_setClass(object.cast_mut(), HighlightPanel::class()) };
        keep_app_inactive(window);
        window.setCollectionBehavior(click_through_behavior(window.collectionBehavior()));
        window.setHidesOnDeactivate(false);
        let_clicks_through(window);
        true
    }

    pub(super) fn set_alpha<R: tauri::Runtime>(overlay: &tauri::WebviewWindow<R>, alpha: f64) {
        if let Ok(window) = overlay.ns_window()
            && let Some(window) = unsafe { window.cast::<NSWindow>().as_ref() }
        {
            window.setAlphaValue(alpha);
        }
    }

    pub(super) fn resign_key<R: tauri::Runtime>(overlay: &tauri::WebviewWindow<R>) {
        if let Ok(window) = overlay.ns_window()
            && let Some(window) = unsafe { window.cast::<NSWindow>().as_ref() }
            && window.isKeyWindow()
        {
            window.orderOut(None);
            window.orderFrontRegardless();
        }
    }

    pub(super) fn after_drawing(webview: *mut AnyObject, then: impl Fn() + 'static) {
        let webview = unsafe { webview.as_ref() }.filter(|webview| {
            webview
                .class()
                .responds_to(sel!(_doAfterNextPresentationUpdate:))
        });
        let Some(webview) = webview else {
            then();
            return;
        };
        let drawn = block2::RcBlock::new(then);
        let _: () = unsafe { msg_send![webview, _doAfterNextPresentationUpdate: &*drawn] };
    }

    pub(crate) fn swappable(current: &AnyClass, panel: &AnyClass, window: &AnyClass) -> bool {
        panel.instance_size() == window.instance_size()
            && current.instance_size() >= window.instance_size()
            && is_subclass(current, window)
    }

    fn is_subclass(class: &AnyClass, ancestor: &AnyClass) -> bool {
        let mut next = Some(class);
        while let Some(class) = next {
            if class == ancestor {
                return true;
            }
            next = class.superclass();
        }
        false
    }

    pub(super) unsafe fn convert(window: *mut NSWindow) -> bool {
        let window = unsafe { &*window };
        let object: &AnyObject = window.as_ref();
        if !swappable(object.class(), LeaderPanel::class(), NSWindow::class()) {
            return false;
        }
        let object: *const AnyObject = object;
        unsafe { objc2::ffi::object_setClass(object.cast_mut(), LeaderPanel::class()) };
        keep_app_inactive(window);
        let mut behavior =
            window.collectionBehavior() | NSWindowCollectionBehavior::FullScreenAuxiliary;
        if !behavior.contains(NSWindowCollectionBehavior::CanJoinAllSpaces) {
            behavior |= NSWindowCollectionBehavior::MoveToActiveSpace;
        }
        window.setCollectionBehavior(behavior);
        window.setHidesOnDeactivate(false);
        true
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use objc2::ClassType;
    use objc2::runtime::NSObject;
    use objc2_app_kit::{NSPanel, NSWindow};

    use super::macos::{click_through_behavior, swappable};
    use objc2_app_kit::NSWindowCollectionBehavior;

    #[test]
    fn a_highlight_overlay_joins_every_space_hides_in_mission_control_and_leaves_window_management()
    {
        let behavior = click_through_behavior(
            NSWindowCollectionBehavior::MoveToActiveSpace
                | NSWindowCollectionBehavior::Managed
                | NSWindowCollectionBehavior::Stationary,
        );
        assert!(behavior.contains(NSWindowCollectionBehavior::CanJoinAllSpaces));
        assert!(behavior.contains(NSWindowCollectionBehavior::Transient));
        assert!(!behavior.contains(NSWindowCollectionBehavior::Stationary));
        assert!(behavior.contains(NSWindowCollectionBehavior::FullScreenAuxiliary));
        assert!(behavior.contains(NSWindowCollectionBehavior::IgnoresCycle));
        assert!(!behavior.contains(NSWindowCollectionBehavior::MoveToActiveSpace));
        assert!(!behavior.contains(NSWindowCollectionBehavior::Managed));
    }

    #[test]
    fn a_window_can_become_a_panel_but_not_another_object() {
        assert!(swappable(
            NSWindow::class(),
            NSPanel::class(),
            NSWindow::class()
        ));
        assert!(!swappable(
            NSObject::class(),
            NSPanel::class(),
            NSWindow::class()
        ));
    }
}
