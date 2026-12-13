//! Places Nimble's own surfaces with the Wayland layer-shell protocol.
//!
//! On Hyprland, Sway and KDE a layer surface lets the leader menu sit above
//! every window and take the keyboard only while it is open. The library is
//! loaded at run time, so a system without `libgtk-layer-shell` still installs
//! and updates Nimble, and the menu falls back to an ordinary window.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

/// Which band of the compositor's stack a surface lives in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Top = 2,
    Overlay = 3,
}

/// How a layer surface takes the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyboard {
    /// The surface never takes keys, so the app underneath keeps them.
    None = 0,
    /// The surface takes every key while it is mapped.
    Exclusive = 1,
}

/// The screen edges a surface is pinned to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Anchors {
    pub left: bool,
    pub right: bool,
    pub top: bool,
    pub bottom: bool,
}

/// Where a bar sits on its display.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

/// What a surface is for.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The leader menu, centred on the active display.
    Menu,
    /// The bar along one edge of a display, reserving `height` logical
    /// pixels in from that edge: a top bar's height or a side rail's width.
    Bar { edge: Edge, height: i32 },
    /// A full-display transparent surface that closes an open bar panel.
    ClickAway,
    /// A full-display click-through surface that draws the focus highlight.
    Highlight,
}

/// How to set up a layer surface for one role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub namespace: &'static str,
    pub layer: Layer,
    pub anchors: Anchors,
    /// Space reserved from other windows; -1 covers other surfaces' reserved space too.
    pub exclusive_zone: i32,
    /// The keyboard mode while the surface is closed.
    pub keyboard: Keyboard,
}

pub const FULL: Anchors = Anchors {
    left: true,
    right: true,
    top: true,
    bottom: true,
};

pub const fn plan(role: Role) -> Plan {
    match role {
        Role::Menu => Plan {
            namespace: "nimble-leader",
            layer: Layer::Overlay,
            anchors: Anchors {
                left: false,
                right: false,
                top: false,
                bottom: false,
            },
            exclusive_zone: 0,
            keyboard: Keyboard::None,
        },
        Role::Bar { edge, height } => Plan {
            namespace: "nimble-bar",
            // Top, not Overlay: fullscreen apps cover the Top layer.
            layer: Layer::Top,
            // Pinned to its own edge and both edges beside it, so a top bar
            // spans the display's width and a side rail its height.
            anchors: Anchors {
                left: !matches!(edge, Edge::Right),
                right: !matches!(edge, Edge::Left),
                top: !matches!(edge, Edge::Bottom),
                bottom: !matches!(edge, Edge::Top),
            },
            exclusive_zone: if height > 0 { height } else { 0 },
            keyboard: Keyboard::None,
        },
        Role::ClickAway => Plan {
            namespace: "nimble-click-away",
            layer: Layer::Top,
            anchors: FULL,
            exclusive_zone: -1,
            keyboard: Keyboard::None,
        },
        Role::Highlight => Plan {
            namespace: "nimble-focus",
            layer: Layer::Overlay,
            anchors: FULL,
            exclusive_zone: -1,
            keyboard: Keyboard::None,
        },
    }
}

/// The keyboard mode a surface needs while it is open or closed. The menu has
/// no other way to read keys on Wayland, so it takes them only while open.
pub const fn keyboard_while(role: Role, open: bool) -> Keyboard {
    match (role, open) {
        (Role::Menu, true) => Keyboard::Exclusive,
        // A clicked panel takes keys at once so Escape works; a click-away
        // surface below it closes it, and closing hands the keys back.
        (Role::Bar { .. }, true) => Keyboard::Exclusive,
        _ => plan(role).keyboard,
    }
}

/// Why layer-shell surfaces can't be used on this system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    NotLinux,
    NotWayland,
    Library,
    Protocol,
}

impl Missing {
    /// What the user reads where the bar would be.
    pub const fn reason(self) -> &'static str {
        match self {
            Self::NotLinux => "The bar uses layer-shell, which only Linux desktops provide.",
            Self::NotWayland => "Nimble can’t find an X11 or Wayland desktop to show the bar on.",
            Self::Library => {
                "Install gtk-layer-shell (package gtk-layer-shell or libgtk-layer-shell0) and restart Nimble to use the bar."
            }
            Self::Protocol => {
                "This desktop doesn’t offer layer-shell, so the bar can’t reserve its space. GNOME is one such desktop."
            }
        }
    }
}

/// Decides availability from what was found, so the order of checks is testable.
pub const fn availability(
    linux: bool,
    wayland: bool,
    gnome: bool,
    library: bool,
    protocol: bool,
) -> Result<(), Missing> {
    if !linux {
        Err(Missing::NotLinux)
    } else if !wayland {
        Err(Missing::NotWayland)
    } else if gnome {
        // GNOME has no layer-shell, so installing the library can't help.
        Err(Missing::Protocol)
    } else if !library {
        Err(Missing::Library)
    } else if !protocol {
        Err(Missing::Protocol)
    } else {
        Ok(())
    }
}

/// Whether this session can show layer surfaces. Call it on the main thread.
pub fn available() -> Result<(), Missing> {
    #[cfg(target_os = "linux")]
    {
        // The session and compositor don't change while Nimble runs.
        static FOUND: std::sync::OnceLock<Result<(), Missing>> = std::sync::OnceLock::new();
        *FOUND.get_or_init(|| {
            if !crate::leader::menu::wayland() {
                return availability(true, false, false, false, false);
            }
            // The desktop tests check the fallback by hiding the library.
            #[cfg(feature = "desktop-tests")]
            if std::env::var_os("NIMBLE_TEST_NO_LAYER_SHELL").is_some() {
                return availability(true, true, false, false, false);
            }
            if crate::gnome::in_gnome_wayland() {
                return availability(true, true, true, false, false);
            }
            let library = native::library();
            let protocol = library.is_some_and(native::Library::supported);
            availability(true, true, false, library.is_some(), protocol)
        })
    }
    #[cfg(not(target_os = "linux"))]
    {
        availability(false, false, false, false, false)
    }
}

#[cfg(target_os = "linux")]
#[cfg(all(target_os = "linux", feature = "desktop-tests"))]
pub use native::click_away_keys;
#[cfg(target_os = "linux")]
pub use native::{
    hide_click_away_everywhere, is_layer_window, map_then_settle, set_anchors, set_exclusive_zone,
    set_input_region, set_keyboard, set_layer, set_monitor, set_window_input_region,
    set_window_monitor, setup, setup_window, show_click_away_everywhere,
};

#[cfg(target_os = "linux")]
mod native {
    use super::{Keyboard, Plan};
    use gtk::glib::object::ObjectType;
    use gtk::prelude::{Cast, WidgetExt};
    use std::ffi::{CStr, c_char, c_int, c_void};
    use std::sync::OnceLock;

    type Window = *mut gtk::ffi::GtkWindow;

    const NAMES: [&CStr; 2] = [c"libgtk-layer-shell.so.0", c"libgtk-layer-shell.so"];

    /// The C functions Nimble uses. The `gtk-layer-shell` crate needs a
    /// different gtk than Tauri, and the package must stay optional.
    #[derive(Clone, Copy)]
    pub struct Library {
        is_supported: Option<unsafe extern "C" fn() -> c_int>,
        init_for_window: unsafe extern "C" fn(Window),
        is_layer_window: unsafe extern "C" fn(Window) -> c_int,
        set_namespace: unsafe extern "C" fn(Window, *const c_char),
        set_layer: unsafe extern "C" fn(Window, c_int),
        set_anchor: unsafe extern "C" fn(Window, c_int, c_int),
        set_exclusive_zone: unsafe extern "C" fn(Window, c_int),
        set_monitor: unsafe extern "C" fn(Window, *mut c_void),
        set_keyboard_mode: Option<unsafe extern "C" fn(Window, c_int)>,
        set_keyboard_interactivity: Option<unsafe extern "C" fn(Window, c_int)>,
    }

    impl Library {
        pub fn supported(self) -> bool {
            // Before 0.6 the library can't tell; it then needs the protocol to init.
            self.is_supported
                .is_none_or(|check| unsafe { check() } != 0)
        }
    }

    unsafe fn symbol<T: Copy>(handle: *mut c_void, name: &CStr) -> Option<T> {
        let found = unsafe { libc::dlsym(handle, name.as_ptr()) };
        (!found.is_null()).then(|| unsafe { std::mem::transmute_copy::<*mut c_void, T>(&found) })
    }

    fn load() -> Option<Library> {
        let handle = NAMES.iter().find_map(|name| {
            let handle = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
            (!handle.is_null()).then_some(handle)
        })?;
        unsafe {
            Some(Library {
                is_supported: symbol(handle, c"gtk_layer_is_supported"),
                init_for_window: symbol(handle, c"gtk_layer_init_for_window")?,
                is_layer_window: symbol(handle, c"gtk_layer_is_layer_window")?,
                set_namespace: symbol(handle, c"gtk_layer_set_namespace")?,
                set_layer: symbol(handle, c"gtk_layer_set_layer")?,
                set_anchor: symbol(handle, c"gtk_layer_set_anchor")?,
                set_exclusive_zone: symbol(handle, c"gtk_layer_set_exclusive_zone")?,
                set_monitor: symbol(handle, c"gtk_layer_set_monitor")?,
                set_keyboard_mode: symbol(handle, c"gtk_layer_set_keyboard_mode"),
                set_keyboard_interactivity: symbol(handle, c"gtk_layer_set_keyboard_interactivity"),
            })
        }
    }

    pub fn library() -> Option<Library> {
        static LIBRARY: OnceLock<Option<Library>> = OnceLock::new();
        *LIBRARY.get_or_init(load)
    }

    fn raw(window: &gtk::ApplicationWindow) -> Window {
        window.upcast_ref::<gtk::Window>().as_ptr()
    }

    pub fn setup(window: &gtk::ApplicationWindow, plan: Plan, monitor: Option<usize>) -> bool {
        setup_window(window.upcast_ref::<gtk::Window>(), plan, monitor)
    }

    pub fn setup_window(window: &gtk::Window, plan: Plan, monitor: Option<usize>) -> bool {
        if super::available().is_err() {
            return false;
        }
        let Some(library) = library() else {
            return false;
        };
        if window.is_visible() {
            return false;
        }
        if window.is_realized() {
            window.unrealize();
        }
        let pointer = window.as_ptr();
        let namespace = std::ffi::CString::new(plan.namespace).unwrap_or_default();
        unsafe {
            (library.init_for_window)(pointer);
            (library.set_namespace)(pointer, namespace.as_ptr());
            (library.set_layer)(pointer, plan.layer as c_int);
            for (edge, on) in [
                (0, plan.anchors.left),
                (1, plan.anchors.right),
                (2, plan.anchors.top),
                (3, plan.anchors.bottom),
            ] {
                (library.set_anchor)(pointer, edge, c_int::from(on));
            }
            (library.set_exclusive_zone)(pointer, plan.exclusive_zone);
            (library.set_monitor)(pointer, gdk_monitor(monitor));
        }
        set_window_keyboard(window, plan.keyboard);
        is_layer_window(window)
    }

    fn gdk_monitor(index: Option<usize>) -> *mut c_void {
        index
            .and_then(|index| i32::try_from(index).ok())
            .and_then(|index| gtk::gdk::Display::default()?.monitor(index))
            .map_or(std::ptr::null_mut(), |monitor| monitor.as_ptr().cast())
    }

    pub fn is_layer_window(window: &gtk::Window) -> bool {
        library().is_some_and(|library| unsafe { (library.is_layer_window)(window.as_ptr()) } != 0)
    }

    pub fn set_exclusive_zone(window: &gtk::ApplicationWindow, zone: i32) {
        if let Some(library) = library() {
            unsafe { (library.set_exclusive_zone)(raw(window), zone) };
        }
    }

    pub fn set_monitor(window: &gtk::ApplicationWindow, monitor: Option<usize>) {
        set_window_monitor(window.upcast_ref::<gtk::Window>(), monitor);
    }

    pub fn set_window_monitor(window: &gtk::Window, monitor: Option<usize>) {
        if let Some(library) = library() {
            unsafe { (library.set_monitor)(window.as_ptr(), gdk_monitor(monitor)) };
        }
    }

    pub fn set_anchors(window: &gtk::ApplicationWindow, anchors: super::Anchors) {
        if let Some(library) = library() {
            let pointer = raw(window);
            for (edge, on) in [
                (0, anchors.left),
                (1, anchors.right),
                (2, anchors.top),
                (3, anchors.bottom),
            ] {
                unsafe { (library.set_anchor)(pointer, edge, c_int::from(on)) };
            }
        }
    }

    /// GTK paints a new layer surface only when the compositor's first
    /// configure changes its size, which never happens for a surface that
    /// asks for its own size, so it would never map. This maps the surface
    /// covering its display (transparent, reserving nothing), then once the
    /// compositor has sized it to the display settles it on `anchors` with
    /// `zone` at its requested size.
    pub fn map_then_settle(window: &gtk::ApplicationWindow, anchors: super::Anchors, zone: i32) {
        use gtk::prelude::{GtkWindowExt, WidgetExt};
        set_anchors(window, super::FULL);
        set_exclusive_zone(window, 0);
        // Until the compositor's first configure arrives, GTK lays the window
        // out at the size it already has.
        let built = window.size();
        let window = window.clone();
        let mut ticks = 0;
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(20), move || {
            // GTK maps the window as soon as it is shown, but on a busy system
            // the compositor's first configure can come several ticks later.
            // Settling before GTK has laid the window out at that size leaves
            // a surface that never maps and reserves nothing. After 10 s,
            // settle anyway in case the display was the size it already had.
            ticks += 1;
            let laid_out = (window.allocated_width(), window.allocated_height());
            if !(window.is_mapped() && laid_out != built) && ticks < 500 {
                return gtk::glib::ControlFlow::Continue;
            }
            let (width, height) = window.size_request();
            set_anchors(&window, anchors);
            set_exclusive_zone(&window, zone);
            window.resize(width.max(1), height.max(1));
            gtk::glib::ControlFlow::Break
        });
    }

    pub fn set_layer(window: &gtk::ApplicationWindow, layer: super::Layer) {
        if let Some(library) = library() {
            unsafe { (library.set_layer)(raw(window), layer as c_int) };
        }
    }

    pub fn set_input_region(window: &gtk::ApplicationWindow, rects: &[(i32, i32, i32, i32)]) {
        set_window_input_region(window.upcast_ref::<gtk::Window>(), rects);
    }

    pub fn set_window_input_region(window: &gtk::Window, rects: &[(i32, i32, i32, i32)]) {
        use gtk::cairo::{RectangleInt, Region};
        let region = Region::create();
        for &(x, y, width, height) in rects {
            let _ = region.union_rectangle(&RectangleInt::new(x, y, width, height));
        }
        window.input_shape_combine_region(Some(&region));
    }

    thread_local! {
        static CLICK_AWAY: std::cell::RefCell<std::collections::BTreeMap<String, gtk::Window>> =
            const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
    }

    /// Shows a transparent full-display surface under `key`'s menu or panel.
    /// Clicks outside a layer surface never reach Nimble, so this surface
    /// catches them and runs `clicked`. Runs on the main thread.
    pub fn show_click_away(
        key: &str,
        monitor: Option<usize>,
        layer: super::Layer,
        clicked: impl Fn() + 'static,
    ) {
        use gtk::prelude::{GtkWindowExt, WidgetExtManual};
        hide_click_away(key);
        let Some(library) = library() else {
            return;
        };
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.set_decorated(false);
        window.set_app_paintable(true);
        if let Some(visual) = WidgetExt::screen(&window).and_then(|screen| screen.rgba_visual()) {
            window.set_visual(Some(&visual));
        }
        let plan = super::plan(super::Role::ClickAway);
        let pointer: Window = window.as_ptr();
        let namespace = std::ffi::CString::new(plan.namespace).unwrap_or_default();
        unsafe {
            (library.init_for_window)(pointer);
            (library.set_namespace)(pointer, namespace.as_ptr());
            (library.set_layer)(pointer, layer as c_int);
            for edge in 0..4 {
                (library.set_anchor)(pointer, edge, 1);
            }
            (library.set_exclusive_zone)(pointer, plan.exclusive_zone);
            (library.set_monitor)(pointer, gdk_monitor(monitor));
        }
        window.add_events(gtk::gdk::EventMask::BUTTON_PRESS_MASK);
        window.connect_button_press_event(move |_, _| {
            clicked();
            gtk::glib::Propagation::Stop
        });
        window.show_all();
        CLICK_AWAY.with_borrow_mut(|all| all.insert(key.to_owned(), window));
    }

    /// The key of `owner`'s click-away surface on display `index`.
    pub fn click_away_key(owner: &str, index: usize) -> String {
        format!("{owner}@{index}")
    }

    /// Shows a click-away surface on every display, so a click on any of
    /// them closes `owner`'s menu or panel and hands the keyboard back.
    pub fn show_click_away_everywhere(
        owner: &str,
        layer: super::Layer,
        clicked: impl Fn() + 'static,
    ) {
        hide_click_away_everywhere(owner);
        let count = gtk::gdk::Display::default().map_or(1, |display| display.n_monitors().max(1));
        let clicked = std::rc::Rc::new(clicked);
        for index in 0..usize::try_from(count).unwrap_or(1) {
            let clicked = std::rc::Rc::clone(&clicked);
            show_click_away(
                &click_away_key(owner, index),
                Some(index),
                layer,
                move || {
                    clicked();
                },
            );
        }
    }

    pub fn hide_click_away_everywhere(owner: &str) {
        let prefix = format!("{owner}@");
        let keys: Vec<String> = CLICK_AWAY.with_borrow(|all| {
            all.keys()
                .filter(|key| key.starts_with(&prefix))
                .cloned()
                .collect()
        });
        for key in keys {
            hide_click_away(&key);
        }
    }

    /// Which click-away surfaces are up, for the desktop tests.
    #[cfg(feature = "desktop-tests")]
    pub fn click_away_keys() -> Vec<String> {
        CLICK_AWAY.with_borrow(|all| all.keys().cloned().collect())
    }

    pub fn hide_click_away(key: &str) {
        if let Some(window) = CLICK_AWAY.with_borrow_mut(|all| all.remove(key)) {
            unsafe { gtk::prelude::WidgetExtManual::destroy(&window) };
        }
    }

    pub fn set_keyboard(window: &gtk::ApplicationWindow, keyboard: Keyboard) {
        set_window_keyboard(window.upcast_ref::<gtk::Window>(), keyboard);
    }

    fn set_window_keyboard(window: &gtk::Window, keyboard: Keyboard) {
        let Some(library) = library() else {
            return;
        };
        let pointer = window.as_ptr();
        unsafe {
            if let Some(mode) = library.set_keyboard_mode {
                mode(pointer, keyboard as c_int);
            } else if let Some(interactive) = library.set_keyboard_interactivity {
                interactive(pointer, c_int::from(keyboard != Keyboard::None));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_floats_centred_above_everything_and_reserves_nothing() {
        let menu = plan(Role::Menu);
        assert_eq!(menu.layer, Layer::Overlay);
        assert_eq!(menu.anchors, Anchors::default());
        assert_eq!(menu.exclusive_zone, 0);
        assert_eq!(menu.keyboard, Keyboard::None);
    }

    #[test]
    fn the_menu_takes_the_keyboard_only_while_open() {
        assert_eq!(keyboard_while(Role::Menu, true), Keyboard::Exclusive);
        assert_eq!(keyboard_while(Role::Menu, false), Keyboard::None);
    }

    #[test]
    fn a_bar_spans_its_edge_reserves_its_height_and_sits_below_fullscreen_apps() {
        let bar = plan(Role::Bar {
            edge: Edge::Top,
            height: 32,
        });
        assert_eq!(bar.layer, Layer::Top);
        assert!(bar.anchors.left && bar.anchors.right && bar.anchors.top);
        assert!(!bar.anchors.bottom);
        assert_eq!(bar.exclusive_zone, 32);
        let bottom = plan(Role::Bar {
            edge: Edge::Bottom,
            height: -4,
        });
        assert!(bottom.anchors.bottom && !bottom.anchors.top);
        assert_eq!(bottom.exclusive_zone, 0);
    }

    #[test]
    fn a_side_rail_spans_its_display_height_and_reserves_its_own_side() {
        let left = plan(Role::Bar {
            edge: Edge::Left,
            height: 52,
        });
        assert_eq!(
            left.anchors,
            Anchors {
                left: true,
                right: false,
                top: true,
                bottom: true
            }
        );
        assert_eq!(left.exclusive_zone, 52);
        let right = plan(Role::Bar {
            edge: Edge::Right,
            height: 52,
        });
        assert!(right.anchors.right && !right.anchors.left);
        assert!(right.anchors.top && right.anchors.bottom);
    }

    #[test]
    fn bar_panels_take_keys_only_while_open() {
        let bar = Role::Bar {
            edge: Edge::Top,
            height: 32,
        };
        assert_eq!(keyboard_while(bar, true), Keyboard::Exclusive);
        assert_eq!(keyboard_while(bar, false), Keyboard::None);
    }

    #[test]
    fn click_away_and_highlight_cover_the_display_without_taking_keys() {
        for role in [Role::ClickAway, Role::Highlight] {
            let surface = plan(role);
            assert_eq!(surface.anchors, FULL);
            assert_eq!(surface.exclusive_zone, -1);
            assert_eq!(keyboard_while(role, true), Keyboard::None);
        }
        assert_eq!(plan(Role::Highlight).layer, Layer::Overlay);
    }

    #[test]
    fn availability_names_the_first_missing_piece() {
        assert_eq!(
            availability(false, true, false, true, true),
            Err(Missing::NotLinux)
        );
        assert_eq!(
            availability(true, false, false, true, true),
            Err(Missing::NotWayland)
        );
        assert_eq!(
            availability(true, true, false, false, false),
            Err(Missing::Library)
        );
        assert_eq!(
            availability(true, true, false, true, false),
            Err(Missing::Protocol)
        );
        assert_eq!(availability(true, true, false, true, true), Ok(()));
    }

    #[test]
    fn gnome_is_never_told_to_install_the_library() {
        for library in [false, true] {
            assert_eq!(
                availability(true, true, true, library, false),
                Err(Missing::Protocol)
            );
        }
    }

    #[test]
    fn every_missing_piece_has_a_reason() {
        for missing in [
            Missing::NotLinux,
            Missing::NotWayland,
            Missing::Library,
            Missing::Protocol,
        ] {
            assert!(missing.reason().ends_with('.'));
        }
        assert!(Missing::Protocol.reason().contains("GNOME"));
    }
}
