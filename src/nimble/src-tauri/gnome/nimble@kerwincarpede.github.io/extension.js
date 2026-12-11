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

function maximised(win) {
    return Boolean(win.get_maximized?.() || win.is_maximized?.());
}

function maximize(win) {
    if (Meta.MaximizeFlags)
        win.maximize(Meta.MaximizeFlags.BOTH);
    else
        win.maximize();
}

function unmaximize(win) {
    if (!maximised(win))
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
        this._noFocus = new Set();
        // New windows Mutter has not shown yet: it places them as they first
        // show, so a move before then is lost. Window id -> timeout source.
        this._pending = new Map();
        this._lastFocus = 0;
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
            this._changed();
        });
        this._connect(global.display, 'notify::focus-window', () => this._focusChanged());
        this._connect(global.workspace_manager, 'active-workspace-changed', () => this._changed());
        this._connect(Main.layoutManager, 'monitors-changed', () => this._emit('DisplaysChanged'));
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
        global.top_window_group.add_child(this._highlight);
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
        if (this._watch)
            Gio.bus_unwatch_name(this._watch);
        this._watch = 0;
        this._dbus.unexport();
        this._dbus = null;
        this._highlight.destroy();
        this._highlight = null;
        this._original = null;
        this._minimisedByNimble = null;
        this._surfaces = null;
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
                    if (this._owner === owner)
                        this._ownerPid = pid;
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
        for (const title of [...this._surfaces.keys()])
            this._release(title);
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
            win.connect('notify::title', changed),
            win.connect('workspace-changed', changed),
            win.connect('unmanaged', () => {
                const tracked = this._windowSignals.get(win) ?? [];
                for (const id of tracked)
                    win.disconnect(id);
                this._windowSignals.delete(win);
                this._shown(win.get_id());
                this._original?.delete(win.get_id());
                this._minimisedByNimble?.delete(win.get_id());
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
        const win = global.display.focus_window;
        if (win && this._noFocus.has(win.get_id())) {
            // The bar and highlight never keep focus: hand it straight back.
            const previous = this._window(this._lastFocus);
            if (previous)
                previous.activate(global.get_current_time());
            return;
        }
        this._lastFocus = win ? win.get_id() : 0;
        this._emit('FocusChanged', new GLib.Variant('(t)', [this._lastFocus]));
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
            if (reserve) {
                // An invisible chrome actor the same size as the bar makes
                // GNOME shrink the work area, so maximised windows stop at it.
                if (!surface.strut) {
                    surface.strut = new St.Widget({reactive: false, opacity: 0});
                    Main.layoutManager.addChrome(surface.strut, {affectsStruts: true, affectsInputRegion: false});
                }
                surface.strut.set_position(x, y);
                surface.strut.set_size(width, height);
            } else if (surface.strut) {
                Main.layoutManager.removeChrome(surface.strut);
                surface.strut.destroy();
                surface.strut = null;
            }
        });
    }

    ReleaseSurfaceAsync([title], invocation) {
        this._run(invocation, () => this._release(title));
    }

    _release(title) {
        const surface = this._surfaces.get(title);
        if (!surface)
            return;
        if (surface.strut) {
            Main.layoutManager.removeChrome(surface.strut);
            surface.strut.destroy();
        }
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
            for (const title of [...(this._surfaces?.keys() ?? [])])
                this._release(title);
            this._highlight?.hide();
        });
    }
}
