// Nimble's GNOME Shell extension.
//
// GNOME gives apps no way to move other windows or reserve screen space on
// Wayland, so this extension does it for Nimble. Layout and Workspace logic
// stay in Nimble; the extension only reports windows and displays and carries
// out requests. It answers only the program that owns Nimble's session bus
// name, and it undoes every change it made when it is turned off.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Mtk from 'gi://Mtk';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

// Raise PROTOCOL whenever the D-Bus interface changes in a way Nimble must
// know about. Nimble refuses an extension whose protocol it does not speak and
// asks for a new sign-in, because GNOME loads updated extensions only then.
const PROTOCOL = 1;
const OWNER = 'io.github.kerwincarpede.Nimble';
const PATH = '/io/github/kerwincarpede/Nimble/Shell';
const IFACE = 'io.github.kerwincarpede.Nimble.Shell1';
const DENIED = `${IFACE}.Error.Denied`;
const FAILED = `${IFACE}.Error.Failed`;

const XML = `<node>
  <interface name="${IFACE}">
    <method name="Version">
      <arg type="u" name="protocol" direction="out"/>
      <arg type="u" name="version" direction="out"/>
    </method>
    <method name="Displays"><arg type="s" name="json" direction="out"/></method>
    <method name="Windows"><arg type="s" name="json" direction="out"/></method>
    <method name="Focused"><arg type="t" name="id" direction="out"/></method>
    <method name="Pointer">
      <arg type="i" name="x" direction="out"/>
      <arg type="i" name="y" direction="out"/>
    </method>
    <method name="Locked"><arg type="b" name="locked" direction="out"/></method>
    <method name="Move">
      <arg type="t" name="id" direction="in"/>
      <arg type="i" name="x" direction="in"/>
      <arg type="i" name="y" direction="in"/>
      <arg type="i" name="width" direction="in"/>
      <arg type="i" name="height" direction="in"/>
    </method>
    <method name="ButtonHeld"><arg type="b" name="held" direction="out"/></method>
    <method name="MovePointer">
      <arg type="i" name="x" direction="in"/>
      <arg type="i" name="y" direction="in"/>
    </method>
    <method name="PasteKeys"/>
    <method name="CopyText"><arg type="s" name="text" direction="in"/></method>
    <method name="LeftKeys"><arg type="u" name="count" direction="in"/></method>
    <method name="Focus"><arg type="t" name="id" direction="in"/></method>
    <method name="Raise"><arg type="t" name="id" direction="in"/></method>
    <method name="SetMinimised">
      <arg type="t" name="id" direction="in"/>
      <arg type="b" name="minimised" direction="in"/>
    </method>
    <method name="HideForUser"><arg type="t" name="id" direction="in"/></method>
    <method name="Close"><arg type="t" name="id" direction="in"/></method>
    <method name="PlaceSurface">
      <arg type="s" name="title" direction="in"/>
      <arg type="i" name="x" direction="in"/>
      <arg type="i" name="y" direction="in"/>
      <arg type="i" name="width" direction="in"/>
      <arg type="i" name="height" direction="in"/>
      <arg type="b" name="reserve" direction="in"/>
      <arg type="b" name="focusable" direction="in"/>
    </method>
    <method name="PlaceBar">
      <arg type="s" name="title" direction="in"/>
      <arg type="(iiii)" name="frame" direction="in"/>
      <arg type="(iiii)" name="strip" direction="in"/>
      <arg type="b" name="keyboard" direction="in"/>
    </method>
    <method name="ReleaseSurface"><arg type="s" name="title" direction="in"/></method>
    <method name="Highlight">
      <arg type="b" name="visible" direction="in"/>
      <arg type="i" name="x" direction="in"/>
      <arg type="i" name="y" direction="in"/>
      <arg type="i" name="width" direction="in"/>
      <arg type="i" name="height" direction="in"/>
      <arg type="i" name="thickness" direction="in"/>
      <arg type="i" name="radius" direction="in"/>
      <arg type="s" name="colour" direction="in"/>
    </method>
    <method name="Restore"/>
    <signal name="WindowsChanged"/>
    <signal name="DisplaysChanged"/>
    <signal name="FocusChanged"><arg type="t" name="id"/></signal>
    <signal name="Unlocked"/>
  </interface>
</node>`;

const BUTTONS = Clutter.ModifierType.BUTTON1_MASK |
    Clutter.ModifierType.BUTTON2_MASK | Clutter.ModifierType.BUTTON3_MASK;
const MODIFIERS = Clutter.ModifierType.SHIFT_MASK | Clutter.ModifierType.CONTROL_MASK |
    Clutter.ModifierType.MOD1_MASK | Clutter.ModifierType.MOD4_MASK |
    Clutter.ModifierType.SUPER_MASK | Clutter.ModifierType.MOD5_MASK;
// The bits of Meta.GrabOp that say a border is held: a direction, or a
// keyboard resize that has no direction yet.
const RESIZING = 0xF200;
const BY_HAND_MS = 3000;
const MODIFIER_TRIES = 200;
const MOST_LEFT = 5000;
const COLOUR = /^#([0-9a-fA-F]{2})([0-9a-fA-F]{2})([0-9a-fA-F]{2})([0-9a-fA-F]{2})?$/;

// St reads #rrggbb and rgba() but not #rrggbbaa, which it draws as transparent.
function stColour(colour) {
    const match = COLOUR.exec(colour);
    if (!match)
        throw new Error(`"${colour}" is not a #rrggbb colour.`);
    const [r, g, b] = match.slice(1, 4).map(hex => parseInt(hex, 16));
    const alpha = match[4] === undefined ? 1 : parseInt(match[4], 16) / 255;
    return {css: `rgba(${r}, ${g}, ${b}, ${alpha.toFixed(3)})`, visible: alpha > 0};
}

function rect(r) {
    return {x: r.x, y: r.y, width: r.width, height: r.height};
}

function sameRect(a, b) {
    return a.x === b.x && a.y === b.y && a.width === b.width && a.height === b.height;
}

// The side of `monitor` GNOME counts reserved space towards, or null when it
// ignores it. Space that touches no edge of its display is never kept clear.
function strutSide(r, monitor) {
    const left = r.x <= monitor.x;
    const right = r.x + r.width >= monitor.x + monitor.width;
    const top = r.y <= monitor.y;
    const bottom = r.y + r.height >= monitor.y + monitor.height;
    if (left && right)
        return top ? 'top' : bottom ? 'bottom' : null;
    if (top && bottom)
        return left ? 'left' : right ? 'right' : null;
    return left ? 'left' : top ? 'top' : right ? 'right' : bottom ? 'bottom' : null;
}

function maximised(win) {
    return Boolean(win.get_maximized?.() || win.is_maximized?.());
}

function borderless(win) {
    if (win.decorated && win.get_client_type?.() === Meta.WindowClientType?.X11)
        return false;
    return win.get_frame_rect().equal(win.get_buffer_rect());
}

function fixedSize(win) {
    return !win.allows_resize() && !maximised(win) && !win.is_fullscreen() && !borderless(win);
}

function maximize(win) {
    if (Meta.MaximizeFlags)
        win.maximize(Meta.MaximizeFlags.BOTH);
    else
        win.maximize();
}

// A window tiled to one side of the display is maximised in one direction.
function partlyMaximised(win) {
    return maximised(win) || Boolean(win.maximized_horizontally || win.maximized_vertically);
}

function unmaximize(win) {
    if (!partlyMaximised(win))
        return;
    if (Meta.MaximizeFlags)
        win.unmaximize(Meta.MaximizeFlags.BOTH);
    else
        win.unmaximize();
}

export default class NimbleExtension extends Extension {
    enable() {
        this._owner = null;
        this._ownerPid = 0;
        // Window id -> {frame, minimised} before the first change Nimble asked
        // for, so turning the extension off puts every window back.
        this._original = new Map();
        this._minimisedByNimble = new Set();
        this._surfaces = new Map();
        // Workspace bars by window title: where each goes, kept even while its
        // window is closed, so a bar is in place the moment it opens.
        this._bars = new Map();
        this._noFocus = new Set();
        // New windows Mutter has not shown yet: it places them as they first
        // show, so a move before then is lost. Window id -> timeout source.
        this._pending = new Map();
        // Windows whose border the user holds, or let go a moment ago: window
        // id -> when that stops counting.
        this._resized = new Map();
        // The window that gets the keyboard back from a bar.
        this._returnTo = 0;
        // The check that the pointer MovePointer moved got there.
        this._pointerSource = 0;
        this._keyboard = null;
        this._modifierSources = new Set();
        this._clickWatch = 0;
        this._changeSource = 0;
        this._signals = [];
        this._windowSignals = new Map();
        this._locked = Main.sessionMode.isLocked;

        this._dbus = Gio.DBusExportedObject.wrapJSObject(XML, this);
        this._dbus.export(Gio.DBus.session, PATH);
        this._watch = Gio.bus_watch_name(
            Gio.BusType.SESSION, OWNER, Gio.BusNameWatcherFlags.NONE,
            (_c, _name, owner) => this._ownerAppeared(owner),
            () => this._ownerVanished());

        this._connect(global.display, 'window-created', (_d, win) => {
            this._track(win);
            this._waitShown(win);
            this._fitBar(win);
            this._changed();
        });
        this._connect(global.display, 'grab-op-begin', (_d, win, op) => {
            if (win && op & RESIZING)
                this._resized.set(win.get_id(), Infinity);
        });
        this._connect(global.display, 'grab-op-end', (_d, win) => {
            if (win && this._resized.has(win.get_id())) {
                this._resized.set(win.get_id(), Date.now() + BY_HAND_MS);
                this._changed();
            }
        });
        this._connect(global.display, 'notify::focus-window', () => this._focusChanged());
        this._connect(global.workspace_manager, 'active-workspace-changed', () => this._changed());
        this._connect(Main.layoutManager, 'monitors-changed', () => this._emit('DisplaysChanged'));
        // A bar or the top bar taking space, and a window covering a display.
        this._connect(global.display, 'workareas-changed', () => this._emit('DisplaysChanged'));
        this._connect(global.display, 'in-fullscreen-changed', () => this._emit('DisplaysChanged'));
        this._connect(Main.sessionMode, 'updated', () => this._sessionChanged());
        for (const actor of global.get_window_actors())
            this._track(actor.meta_window);

        this._highlight = new St.Widget({
            reactive: false,
            can_focus: false,
            track_hover: false,
            visible: false,
            name: 'nimble-highlight',
        });
        global.window_group.add_child(this._highlight);
    }

    disable() {
        // GNOME keeps the extension on at the lock screen (session-modes in
        // metadata.json), so this runs only when the user or a sign-out turns
        // it off. Put every window back where it was before Nimble moved it.
        this.RestoreAsync(null, null);
        if (this._changeSource)
            GLib.source_remove(this._changeSource);
        this._changeSource = 0;
        for (const [object, id] of this._signals)
            object.disconnect(id);
        this._signals = [];
        for (const [win, ids] of this._windowSignals) {
            for (const id of ids)
                win.disconnect(id);
        }
        this._windowSignals.clear();
        for (const source of this._pending.values())
            GLib.source_remove(source);
        this._pending.clear();
        for (const source of this._modifierSources)
            GLib.source_remove(source);
        this._modifierSources.clear();
        this._keyboard = null;
        if (this._watch)
            Gio.bus_unwatch_name(this._watch);
        this._watch = 0;
        this._dbus.unexport();
        this._dbus = null;
        this._highlight.destroy();
        this._highlight = null;
        if (this._pointerSource)
            GLib.source_remove(this._pointerSource);
        this._pointerSource = 0;
        this._original = null;
        this._minimisedByNimble = null;
        this._resized = null;
        this._surfaces = null;
        this._bars = null;
        this._noFocus = null;
    }

    // --- Who may call -----------------------------------------------------

    _ownerAppeared(owner) {
        this._owner = owner;
        this._ownerPid = 0;
        Gio.DBus.session.call(
            'org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus',
            'GetConnectionUnixProcessID', new GLib.Variant('(s)', [owner]),
            new GLib.VariantType('(u)'), Gio.DBusCallFlags.NONE, -1, null,
            (connection, result) => {
                try {
                    const [pid] = connection.call_finish(result).deepUnpack();
                    if (this._owner !== owner)
                        return;
                    this._ownerPid = pid;
                    // Nimble has no bars here yet, or lost them when the
                    // extension was turned off; have it place them.
                    this._emit('DisplaysChanged');
                } catch (e) {
                    logError(e, 'Nimble: could not read the caller process');
                }
            });
    }

    _ownerVanished() {
        // Nimble quit or crashed. Its own recovery restores Workspaces on the
        // next start; release the bar's space now so nothing is left reserved.
        this._owner = null;
        this._ownerPid = 0;
        this._releaseAll();
        this._highlight?.hide();
    }

    _allowed(invocation) {
        if (!invocation)
            return true;
        if (this._owner && invocation.get_sender() === this._owner)
            return true;
        invocation.return_dbus_error(DENIED,
            `Only the program that owns ${OWNER} may use this interface.`);
        return false;
    }

    _run(invocation, work) {
        if (!this._allowed(invocation))
            return;
        try {
            const value = work();
            invocation?.return_value(value ?? null);
        } catch (e) {
            invocation?.return_dbus_error(FAILED, String(e?.message ?? e));
        }
    }

    // --- Events -----------------------------------------------------------

    _connect(object, signal, handler) {
        this._signals.push([object, object.connect(signal, handler)]);
    }

    _track(win) {
        if (!win || this._windowSignals.has(win))
            return;
        const changed = () => this._changed();
        const ids = [
            win.connect('position-changed', changed),
            win.connect('size-changed', changed),
            // An app unminimising its own window, as launching it again can,
            // keeps Nimble's mark: the window still belongs to a hidden
            // Workspace until Nimble shows or focuses it.
            win.connect('notify::minimized', changed),
            win.connect('notify::title', () => {
                this._fitBar(win);
                this._changed();
            }),
            win.connect('workspace-changed', changed),
            win.connect('unmanaged', () => {
                const tracked = this._windowSignals.get(win) ?? [];
                for (const id of tracked)
                    win.disconnect(id);
                this._windowSignals.delete(win);
                this._shown(win.get_id());
                this._original?.delete(win.get_id());
                this._minimisedByNimble?.delete(win.get_id());
                this._resized?.delete(win.get_id());
                this._barClosed(win.get_id());
                this._changed();
            }),
        ];
        this._windowSignals.set(win, ids);
    }

    _waitShown(win) {
        const id = win.get_id();
        if (this._pending.has(id))
            return;
        // A window created minimised never shows; stop waiting after a while.
        this._pending.set(id, GLib.timeout_add(GLib.PRIORITY_DEFAULT, 3000, () => {
            this._pending.delete(id);
            this._changed();
            return GLib.SOURCE_REMOVE;
        }));
        // Disconnected with the window's other signals.
        this._windowSignals.get(win)?.push(win.connect('shown', () => {
            if (!this._pending.has(id))
                return;
            this._shown(id);
            this._fitBar(win);
            this._changed();
        }));
    }

    _shown(id) {
        const source = this._pending.get(id);
        if (source)
            GLib.source_remove(source);
        this._pending.delete(id);
    }

    _emit(name, params = null) {
        if (!this._owner)
            return;
        try {
            Gio.DBus.session.emit_signal(this._owner, PATH, IFACE, name, params);
        } catch (e) {
            logError(e, `Nimble: could not send ${name}`);
        }
    }

    _changed() {
        if (this._changeSource)
            return;
        this._changeSource = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 30, () => {
            this._changeSource = 0;
            this._emit('WindowsChanged');
            return GLib.SOURCE_REMOVE;
        });
    }

    _focusChanged() {
        const id = global.display.focus_window?.get_id() ?? 0;
        if (id && this._noFocus.has(id)) {
            // A closed bar and the highlight never keep focus.
            this._handBack();
            return;
        }
        if (!this._bar(id))
            this._returnTo = id;
        this._emit('FocusChanged', new GLib.Variant('(t)', [id]));
    }

    // Gives the keyboard to the window that had it before a bar took it, or to
    // none when that window is gone, hidden or on another GNOME workspace.
    _handBack() {
        const previous = this._window(this._returnTo);
        const now = global.display.get_current_time_roundtrip();
        if (previous && !previous.minimized && this._onCurrentWorkspace(previous))
            previous.focus(now);
        else
            global.display.unset_input_focus(now);
    }

    // Mutter moves the focus when the user clicks a window, but not for the
    // empty desktop or GNOME's own top bar. A click there leaves the bar too.
    // The click itself always goes on to whatever is under the pointer.
    _watchClicks() {
        const wanted = [...this._bars.values()].some(bar => bar.id && bar.keyboard);
        if (wanted && !this._clickWatch) {
            this._clickWatch = global.stage.connect('captured-event', (_stage, event) => {
                const type = event.type();
                if (type === Clutter.EventType.BUTTON_PRESS || type === Clutter.EventType.TOUCH_BEGIN)
                    this._pressed(event);
                return Clutter.EVENT_PROPAGATE;
            });
        } else if (!wanted && this._clickWatch) {
            global.stage.disconnect(this._clickWatch);
            this._clickWatch = 0;
        }
    }

    _pressed(event) {
        if (!this._bar(global.display.focus_window?.get_id()))
            return;
        for (let actor = global.stage.get_event_actor(event); actor; actor = actor.get_parent()) {
            if (actor instanceof Meta.WindowActor)
                return;
        }
        this._handBack();
    }

    _sessionChanged() {
        const locked = Main.sessionMode.isLocked;
        if (this._locked && !locked)
            this._emit('Unlocked');
        this._locked = locked;
    }

    // --- Lookups ----------------------------------------------------------

    // Every window on every GNOME workspace, so Nimble keeps the members of
    // its Workspaces while the user is on another GNOME workspace. Nimble lays
    // out only the windows marked currentWorkspace.
    _windows() {
        return global.get_window_actors()
            .map(actor => actor.meta_window)
            .filter(win => win && !win.is_override_redirect());
    }

    _onCurrentWorkspace(win) {
        const workspace = global.workspace_manager.get_active_workspace();
        return win.is_on_all_workspaces() || win.get_workspace() === workspace;
    }

    _window(id) {
        if (!id)
            return null;
        return global.get_window_actors()
            .map(actor => actor.meta_window)
            .find(win => win && win.get_id() === Number(id)) ?? null;
    }

    _require(id) {
        const win = this._window(id);
        if (!win)
            throw new Error(`Window ${id} is gone.`);
        return win;
    }

    _remember(win) {
        const id = win.get_id();
        if (!this._original.has(id))
            this._original.set(id, {
                frame: rect(win.get_frame_rect()),
                minimised: win.minimized,
                maximised: maximised(win),
            });
    }

    _nimbleWindow(title) {
        return global.get_window_actors()
            .map(actor => actor.meta_window)
            .find(win => win && win.get_title() === title &&
                (!this._ownerPid || win.get_pid() === this._ownerPid)) ?? null;
    }

    // --- Interface --------------------------------------------------------

    VersionAsync(_params, invocation) {
        this._run(invocation, () => new GLib.Variant('(uu)', [PROTOCOL, this.metadata.version ?? 0]));
    }

    DisplaysAsync(_params, invocation) {
        this._run(invocation, () => {
            const workspace = global.workspace_manager.get_active_workspace();
            const primary = global.display.get_primary_monitor();
            const displays = Main.layoutManager.monitors.map((monitor, index) => ({
                id: `monitor-${index}`,
                name: `Display ${index + 1}`,
                index,
                frame: rect(monitor),
                workArea: rect(workspace.get_work_area_for_monitor(index)),
                clearArea: this._clearArea(monitor, workspace.get_work_area_for_monitor(index)),
                fullscreen: global.display.get_monitor_in_fullscreen(index),
                scale: global.display.get_monitor_scale(index),
                primary: index === primary,
            }));
            return new GLib.Variant('(s)', [JSON.stringify(displays)]);
        });
    }

    WindowsAsync(_params, invocation) {
        this._run(invocation, () => {
            const windows = this._windows().map(win => ({
                id: win.get_id(),
                pid: win.get_pid(),
                title: win.get_title() ?? '',
                wmClass: win.get_wm_class() ?? '',
                appId: win.get_gtk_application_id() ?? win.get_sandboxed_app_id?.() ?? '',
                frame: rect(win.get_frame_rect()),
                monitor: win.get_monitor(),
                minimised: win.minimized,
                normal: win.get_window_type() === Meta.WindowType.NORMAL,
                transient: Boolean(win.get_transient_for()),
                resizable: win.allows_resize(),
                fullscreen: win.is_fullscreen(),
                maximised: maximised(win),
                resizedByHand: Date.now() < (this._resized.get(win.get_id()) ?? 0),
                fixedSize: fixedSize(win),
                nimble: Boolean(this._ownerPid) && win.get_pid() === this._ownerPid,
                currentWorkspace: this._onCurrentWorkspace(win),
                shown: !this._pending.has(win.get_id()),
                // Hidden for another Nimble Workspace, even if the app has
                // since unminimised it itself; Nimble clears it on showing.
                hiddenByNimble: this._minimisedByNimble.has(win.get_id()),
            }));
            return new GLib.Variant('(s)', [JSON.stringify(windows)]);
        });
    }

    FocusedAsync(_params, invocation) {
        this._run(invocation, () => {
            const win = global.display.focus_window;
            return new GLib.Variant('(t)', [win ? win.get_id() : 0]);
        });
    }

    PointerAsync(_params, invocation) {
        this._run(invocation, () => {
            const [x, y] = global.get_pointer();
            return new GLib.Variant('(ii)', [x, y]);
        });
    }

    ButtonHeldAsync(_params, invocation) {
        this._run(invocation, () => {
            const [, , held] = global.get_pointer();
            return new GLib.Variant('(b)', [(held & BUTTONS) !== 0]);
        });
    }

    MovePointerAsync([x, y], invocation) {
        this._run(invocation, () => this._movePointer(x, y, 2));
    }

    _movePointer(x, y, tries) {
        if (this._pointerSource)
            GLib.source_remove(this._pointerSource);
        global.stage.context.get_backend().get_default_seat().warp_pointer(x, y);
        // The move lands a moment later. A pressure barrier, such as the hot
        // corner's, holds a pointer that starts on it to the barrier's line;
        // a second move from there goes through.
        this._pointerSource = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 50, () => {
            this._pointerSource = 0;
            const [atX, atY] = global.get_pointer();
            if ((atX !== x || atY !== y) && tries > 1)
                this._movePointer(x, y, tries - 1);
            return GLib.SOURCE_REMOVE;
        });
    }

    PasteKeysAsync(_params, invocation) {
        this._whenModifiersUp(invocation, () => {
            this._pressKey(Clutter.KEY_Shift_L, true);
            try {
                this._pressKey(Clutter.KEY_Insert, true);
                this._pressKey(Clutter.KEY_Insert, false);
            } finally {
                this._pressKey(Clutter.KEY_Shift_L, false);
            }
        });
    }

    CopyTextAsync([text], invocation) {
        this._run(invocation, () => {
            const clipboard = St.Clipboard.get_default();
            clipboard.set_text(St.ClipboardType.CLIPBOARD, text);
            clipboard.set_text(St.ClipboardType.PRIMARY, text);
        });
    }

    LeftKeysAsync([count], invocation) {
        this._whenModifiersUp(invocation, () => {
            for (let pressed = 0; pressed < Math.min(count, MOST_LEFT); pressed++) {
                this._pressKey(Clutter.KEY_Left, true);
                this._pressKey(Clutter.KEY_Left, false);
            }
        });
    }

    _pressKey(key, down) {
        this._keyboard ??= global.stage.context.get_backend().get_default_seat()
            .create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
        this._keyboard.notify_keyval(GLib.get_monotonic_time(), key,
            down ? Clutter.KeyState.PRESSED : Clutter.KeyState.RELEASED);
    }

    _whenModifiersUp(invocation, work) {
        if (!this._allowed(invocation))
            return;
        let tries = 0;
        const attempt = () => {
            const [, , held] = global.get_pointer();
            const waiting = (held & MODIFIERS) !== 0;
            if (waiting && ++tries < MODIFIER_TRIES)
                return GLib.SOURCE_CONTINUE;
            this._modifierSources.delete(source);
            this._run(invocation, () => {
                if (waiting)
                    throw new Error('A modifier key is still held.');
                if (Main.sessionMode.isLocked)
                    throw new Error('The screen is locked.');
                work();
            });
            return GLib.SOURCE_REMOVE;
        };
        const source = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 10, attempt);
        this._modifierSources.add(source);
    }

    LockedAsync(_params, invocation) {
        this._run(invocation, () => new GLib.Variant('(b)', [Main.sessionMode.isLocked]));
    }

    MoveAsync([id, x, y, width, height], invocation) {
        this._run(invocation, () => {
            const win = this._require(id);
            this._remember(win);
            unmaximize(win);
            win.move_resize_frame(true, x, y, width, height);
        });
    }

    FocusAsync([id], invocation) {
        this._run(invocation, () => {
            const win = this._require(id);
            this._minimisedByNimble.delete(win.get_id());
            // Outside an input event global.get_current_time() is stale or 0,
            // and Mutter then refuses to take focus from a window the user
            // clicked since, such as Nimble's own. Ask the display for now.
            Main.activateWindow(win, global.display.get_current_time_roundtrip());
        });
    }

    RaiseAsync([id], invocation) {
        this._run(invocation, () => this._require(id).raise());
    }

    SetMinimisedAsync([id, minimised], invocation) {
        this._run(invocation, () => {
            const win = this._require(id);
            this._remember(win);
            if (minimised && !win.minimized) {
                win.minimize();
                this._minimisedByNimble.add(win.get_id());
            } else if (!minimised && win.minimized) {
                win.unminimize();
                this._minimisedByNimble.delete(win.get_id());
            }
        });
    }

    // A Leader Cut hiding an app for the user. The window is the user's
    // choice from then on: it is not marked as hidden by Nimble, so turning
    // the extension off leaves it minimised and Benches still see it once
    // the app shows it again.
    HideForUserAsync([id], invocation) {
        this._run(invocation, () => {
            const win = this._require(id);
            this._minimisedByNimble.delete(win.get_id());
            if (!win.minimized)
                win.minimize();
        });
    }

    CloseAsync([id], invocation) {
        this._run(invocation, () => this._require(id).delete(global.get_current_time()));
    }

    PlaceSurfaceAsync([title, x, y, width, height, reserve, focusable], invocation) {
        this._run(invocation, () => {
            const win = this._nimbleWindow(title);
            if (!win)
                throw new Error(`Nimble's window "${title}" is not open.`);
            const id = win.get_id();
            let surface = this._surfaces.get(title);
            if (!surface || surface.id !== id) {
                // Remember what Nimble's window was like so releasing it, or
                // turning the extension off, undoes above and sticky.
                surface = {id, strut: surface?.strut ?? null, wasAbove: win.is_above(), wasSticky: win.is_on_all_workspaces()};
                this._surfaces.set(title, surface);
            }
            win.make_above();
            win.stick();
            win.move_resize_frame(false, x, y, width, height);
            if (focusable)
                this._noFocus.delete(id);
            else
                this._noFocus.add(id);
            this._reserve(surface, reserve ? {x, y, width, height} : null);
        });
    }

    // Places a Workspace bar. `frame` is its window, which grows to hold an
    // open panel; `strip` is the space kept clear of other windows, which does
    // not, and is empty for none. `keyboard` gives the bar the keyboard once;
    // without it the bar never keeps focus. A bar that is not open yet is
    // placed when it opens.
    PlaceBarAsync([title, frame, strip, keyboard], invocation) {
        this._run(invocation, () => {
            const bar = this._bars.get(title) ?? {id: 0, strut: null};
            this._bars.set(title, bar);
            const [x, y, width, height] = frame;
            const [stripX, stripY, stripWidth, stripHeight] = strip;
            const takes = keyboard && !bar.keyboard;
            bar.frame = {x, y, width, height};
            bar.strip = stripWidth > 0 && stripHeight > 0
                ? {x: stripX, y: stripY, width: stripWidth, height: stripHeight} : null;
            bar.keyboard = keyboard;
            const win = this._nimbleWindow(title);
            if (!win)
                return;
            this._fitBar(win);
            if (takes)
                win.focus(global.display.get_current_time_roundtrip());
        });
    }

    _bar(id) {
        return id ? [...this._bars.values()].find(bar => bar.id === id) : undefined;
    }

    // Makes `win` match what Nimble asked for, if it is one of its bars.
    _fitBar(win) {
        const bar = this._bars?.get(win.get_title());
        if (!bar || this._nimbleWindow(win.get_title()) !== win)
            return;
        const id = win.get_id();
        if (bar.id !== id) {
            bar.id = id;
            // A dock stays above other windows and below a fullscreen one, is
            // on every workspace, and is left out of Alt+Tab and the overview.
            win.set_type(Meta.WindowType.DOCK);
        }
        if (bar.keyboard)
            this._noFocus.delete(id);
        else
            this._noFocus.add(id);
        // Mutter cannot move a window it has not shown; 'shown' comes back here.
        if (this._pending.has(id))
            return;
        const {x, y, width, height} = bar.frame;
        win.move_resize_frame(false, x, y, width, height);
        this._reserve(bar, bar.strip);
        this._watchClicks();
        if (!bar.keyboard && global.display.focus_window === win)
            this._handBack();
    }

    _barClosed(id) {
        const bar = this._bars && this._bar(id);
        if (!bar)
            return;
        bar.id = 0;
        bar.keyboard = false;
        this._noFocus.delete(id);
        this._reserve(bar, null);
        this._watchClicks();
    }

    // Keeps `area` clear of maximised and tiled windows through an invisible
    // chrome actor, or gives it back when `area` is null. GNOME ignores space
    // that touches no screen edge, such as a bar below the top bar, so the
    // actor runs on to the nearest edge of its display.
    _reserve(holder, area) {
        if (!area) {
            if (holder.strut) {
                Main.layoutManager.removeChrome(holder.strut);
                holder.strut.destroy();
                holder.strut = null;
            }
            return;
        }
        const index = global.display.get_monitor_index_for_rect(new Mtk.Rectangle(area));
        const monitor = Main.layoutManager.monitors[index];
        if (!monitor)
            throw new Error('No display holds the space to reserve.');
        const reserved = rect(monitor);
        if (area.width >= area.height) {
            if (area.y + area.height / 2 < monitor.y + monitor.height / 2) {
                reserved.height = area.y + area.height - monitor.y;
            } else {
                reserved.y = area.y;
                reserved.height = monitor.y + monitor.height - area.y;
            }
        } else if (area.x + area.width / 2 < monitor.x + monitor.width / 2) {
            reserved.width = area.x + area.width - monitor.x;
        } else {
            reserved.x = area.x;
            reserved.width = monitor.x + monitor.width - area.x;
        }
        if (!holder.strut) {
            holder.strut = new St.Widget({reactive: false, opacity: 0});
            holder.strut.set_position(reserved.x, reserved.y);
            holder.strut.set_size(reserved.width, reserved.height);
            Main.layoutManager.addChrome(holder.strut, {affectsStruts: true});
        } else if (!sameRect(rect(holder.strut), reserved)) {
            holder.strut.set_position(reserved.x, reserved.y);
            holder.strut.set_size(reserved.width, reserved.height);
        }
    }

    // A display's work area as it would be without Nimble's own reserved
    // space, so a bar is never placed below itself. GNOME reports only the
    // area with every strut taken off, so this takes off all but Nimble's.
    _clearArea(monitor, workArea) {
        const own = [...this._bars.values(), ...this._surfaces.values()]
            .map(holder => holder.strut).filter(Boolean);
        if (own.length === 0)
            return rect(workArea);
        let [left, top] = [monitor.x, monitor.y];
        let [right, bottom] = [left + monitor.width, top + monitor.height];
        for (const {actor, affectsStruts} of Main.layoutManager._trackedActors) {
            if (!affectsStruts || own.includes(actor) ||
                Main.layoutManager.findMonitorForActor(actor) !== monitor)
                continue;
            const [x, y] = actor.get_transformed_position().map(Math.round);
            const [width, height] = actor.get_transformed_size().map(Math.round);
            switch (strutSide({x, y, width, height}, monitor)) {
            case 'top': top = Math.max(top, y + height); break;
            case 'bottom': bottom = Math.min(bottom, y); break;
            case 'left': left = Math.max(left, x + width); break;
            case 'right': right = Math.min(right, x); break;
            }
        }
        return {x: left, y: top, width: right - left, height: bottom - top};
    }

    ReleaseSurfaceAsync([title], invocation) {
        this._run(invocation, () => this._release(title));
    }

    _releaseAll() {
        for (const title of [...(this._bars?.keys() ?? []), ...(this._surfaces?.keys() ?? [])])
            this._release(title);
    }

    _release(title) {
        const bar = this._bars.get(title);
        if (bar) {
            const win = this._window(bar.id);
            if (win && global.display.focus_window === win)
                this._handBack();
            this._barClosed(bar.id);
            win?.set_type(Meta.WindowType.NORMAL);
            this._bars.delete(title);
        }
        const surface = this._surfaces.get(title);
        if (!surface)
            return;
        this._reserve(surface, null);
        const win = this._window(surface.id);
        if (win && !surface.wasAbove)
            win.unmake_above();
        if (win && !surface.wasSticky)
            win.unstick();
        this._noFocus?.delete(surface.id);
        this._surfaces.delete(title);
    }

    HighlightAsync([visible, x, y, width, height, thickness, radius, colour], invocation) {
        this._run(invocation, () => {
            if (!visible) {
                this._highlight.hide();
                return;
            }
            const paint = stColour(colour);
            const border = Math.max(1, Math.min(thickness, 32));
            const round = Math.max(0, Math.min(radius, 64));
            this._highlight.set_style(
                `border: ${border}px solid ${paint.css}; border-radius: ${round}px; background-color: transparent;`);
            this._highlight.set_position(x - border, y - border);
            this._highlight.set_size(width + 2 * border, height + 2 * border);
            this._highlight.show();
            // Fail loudly rather than draw nothing if St did not read the colour.
            const drawn = this._highlight.get_theme_node().get_border_color(St.Side.TOP);
            if (paint.visible && (drawn.alpha ?? drawn.get_alpha_byte?.()) === 0)
                throw new Error(`GNOME drew "${colour}" as transparent.`);
        });
    }

    RestoreAsync(_params, invocation) {
        this._run(invocation, () => {
            for (const [id, original] of this._original ?? []) {
                const win = this._window(id);
                if (!win)
                    continue;
                if (this._minimisedByNimble.has(id) && win.minimized)
                    win.unminimize();
                if (!win.minimized) {
                    unmaximize(win);
                    win.move_resize_frame(true, original.frame.x, original.frame.y,
                        original.frame.width, original.frame.height);
                    if (original.maximised)
                        maximize(win);
                }
            }
            this._original?.clear();
            this._minimisedByNimble?.clear();
            this._releaseAll();
            this._highlight?.hide();
        });
    }
}
