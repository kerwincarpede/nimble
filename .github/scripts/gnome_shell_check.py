#!/usr/bin/env python3
"""Drives Nimble's GNOME extension in a headless GNOME Shell.

Run inside a container of a distribution that ships a supported GNOME:

    dbus-run-session -- python3 .github/scripts/gnome_shell_check.py

GNOME 49 removed nested mode, so this starts `gnome-shell --headless
--virtual-monitor` on the private session bus that dbus-run-session provides.
It cannot prove real monitor behaviour. It checks, the way Nimble calls it:

- callers that don't own Nimble's bus name are refused;
- the focus highlight draws a visible border in the colour Nimble sends;
- three windows tile into columns (a layout);
- a window can hang off the edge, as a side window does in Scrolling, and
  raising one brings it to the front without moving the focus;
- Nimble can tell whether a mouse button is held;
- hiding a Workspace minimises its windows and showing it brings them back;
- locking the screen leaves every window alone, and Nimble hears the unlock;
- turning the extension off puts every window back, and on again works;
- a killed Nimble leaves windows reachable, and the next Nimble restores them.
"""

from __future__ import annotations

import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
UUID = "nimble@kerwincarpede.github.io"
SOURCE = ROOT / "src/nimble/src-tauri/gnome" / UUID
OWNER = "io.github.kerwincarpede.Nimble"
SHELL = "org.gnome.Shell"
PATH = "/io/github/kerwincarpede/Nimble/Shell"
IFACE = "io.github.kerwincarpede.Nimble.Shell1"
SIZE = (1280, 800)
# Cairo keeps GTK off the container's missing GPU, so the windows draw and
# answer resizes promptly.
DRAWING = {"GSK_RENDERER": "cairo", "LIBGL_ALWAYS_SOFTWARE": "1"}
TITLES = [f"Nimble check {n}" for n in range(1, 4)]

WINDOWS_APP = """
import sys
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gio, GLib, Gtk
app = Gtk.Application(application_id="io.github.kerwincarpede.NimbleCheck")
def fullscreen(action, title):
    for window in app.get_windows():
        if window.get_title() == title.unpack():
            window.unfullscreen() if window.is_fullscreen() else window.fullscreen()
action = Gio.SimpleAction.new("fullscreen", GLib.VariantType("s"))
action.connect("activate", fullscreen)
app.add_action(action)
def activate(app):
    for title in sys.argv[1:]:
        window = Gtk.ApplicationWindow(application=app, title=title)
        window.set_default_size(400, 300)
        window.present()
app.connect("activate", activate)
app.run([sys.argv[0]])
"""

# A stand-in for Nimble: owns the bus name, then runs one request per line. It
# opens its own windows too, since the extension places only Nimble's.
OWNER_APP = """
import sys, threading
from gi.repository import Gio, GLib
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
signals = []
bus.signal_subscribe(None, sys.argv[4], None, sys.argv[3], None, 0,
    lambda *signal: signals.append((signal[4], signal[5].unpack())))
reply = bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
    "RequestName", GLib.Variant("(su)", (sys.argv[1], 4)), GLib.VariantType("(u)"), 0, -1)
assert reply.unpack()[0] == 1, "could not own the name"
windows = {}

def open_window(title, width, height):
    import gi
    gi.require_version("Gtk", "4.0")
    from gi.repository import Gtk
    Gtk.init()
    window = Gtk.Window(title=title, decorated=False)
    window.set_default_size(width, height)
    window.present()
    windows[title] = window

def run(line):
    method, signature, args = line.rstrip("\\n").split("\\t")
    args = eval(args)
    if method == "signals":
        return signals
    if method == "open":
        return open_window(*args)
    if method == "shut":
        return windows.pop(args[0]).destroy()
    body = GLib.Variant(signature, tuple(args)) if signature else None
    out = bus.call_sync(sys.argv[2], sys.argv[3], sys.argv[4], method, body, None, 0, 5000)
    return out.unpack() if out else ()

def answer(line):
    try:
        print("ok\\t" + repr(run(line)), flush=True)
    except Exception as error:
        print("error\\t" + str(error).replace("\\n", " "), flush=True)

def read():
    for line in sys.stdin:
        GLib.idle_add(answer, line)
    GLib.idle_add(loop.quit)

loop = GLib.MainLoop()
threading.Thread(target=read, daemon=True).start()
print("owned", flush=True)
loop.run()
"""


def columns(count: int, area: dict) -> list[dict]:
    """Equal columns across a work area, the simplest Nimble layout."""
    width = area["width"] // count
    return [
        {"x": area["x"] + i * width, "y": area["y"], "width": width, "height": area["height"]}
        for i in range(count)
    ]


def near(a: dict, b: dict, tolerance: int = 4) -> bool:
    return all(abs(a[k] - b[k]) <= tolerance for k in ("x", "y", "width", "height"))


# The headless shell, so waits stop as soon as it exits instead of timing out.
SHELL_PROCESS: subprocess.Popen | None = None


def wait(what: str, check, seconds: float = 20.0):
    deadline = time.monotonic() + seconds
    last = None
    while time.monotonic() < deadline:
        if SHELL_PROCESS is not None and SHELL_PROCESS.poll() is not None:
            raise AssertionError(
                f"GNOME Shell exited with code {SHELL_PROCESS.returncode} while waiting for {what}. "
                "Its output is above."
            )
        try:
            value = check()
            if value:
                return value
        except Exception as error:  # noqa: BLE001 - keep polling until the deadline
            last = error
        time.sleep(0.2)
    raise AssertionError(f"Timed out waiting for {what}. {last or ''}")


class Nimble:
    """A process that owns Nimble's bus name and calls the extension."""

    def __init__(self) -> None:
        self.process = subprocess.Popen(
            [sys.executable, "-c", OWNER_APP, OWNER, SHELL, PATH, IFACE],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            env={**os.environ, **DRAWING},
        )
        assert self.process.stdout.readline().strip() == "owned"

    def call(self, method: str, signature: str = "", *args):
        self.process.stdin.write(f"{method}\t{signature}\t{list(args)!r}\n")
        self.process.stdin.flush()
        status, value = self.process.stdout.readline().rstrip("\n").split("\t", 1)
        if status != "ok":
            raise RuntimeError(f"{method}: {value}")
        return eval(value)  # noqa: S307 - our own child's repr of D-Bus values

    def windows(self) -> list[dict]:
        return [w for w in json.loads(self.call("Windows")[0]) if w["title"] in TITLES]

    def signals(self, name: str) -> list[tuple]:
        """What every `name` signal sent to this process so far carried."""
        return [values for signal, values in self.call("signals") if signal == name]

    def kill(self) -> None:
        self.process.send_signal(signal.SIGKILL)
        self.process.wait()

    def close(self) -> None:
        self.process.stdin.close()
        self.process.wait(timeout=5)


def gnome(*args: str) -> str:
    return subprocess.run(args, check=True, capture_output=True, text=True).stdout


def install(home: Path) -> None:
    target = home / ".local/share/gnome-shell/extensions" / UUID
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copytree(SOURCE, target)
    gnome("gsettings", "set", "org.gnome.shell", "enabled-extensions", f"['{UUID}']")
    gnome("gsettings", "set", "org.gnome.shell", "disable-extension-version-validation", "false")


def screen_saver(method: str, *args: str) -> None:
    gnome("gdbus", "call", "--session", "--dest", "org.gnome.ScreenSaver",
          "--object-path", "/org/gnome/ScreenSaver", "--method", f"org.gnome.ScreenSaver.{method}", *args)


def refused_without_the_name() -> None:
    result = subprocess.run(
        ["gdbus", "call", "--session", "--dest", SHELL, "--object-path", PATH,
         "--method", f"{IFACE}.Windows"],
        capture_output=True, text=True,
    )
    assert result.returncode != 0 and "Denied" in result.stderr, result.stderr


def start_shell(*monitors: tuple[int, int]) -> subprocess.Popen:
    """A headless GNOME Shell with the extension, in a home of its own."""
    global SHELL_PROCESS
    home = Path(tempfile.mkdtemp(prefix="nimble-gnome-"))
    runtime = home / "run"
    runtime.mkdir(mode=0o700)
    os.environ.update(HOME=str(home), XDG_RUNTIME_DIR=str(runtime), XDG_CURRENT_DESKTOP="GNOME",
                      XDG_SESSION_TYPE="wayland", GSETTINGS_BACKEND="keyfile")
    install(home)
    print(gnome("gnome-shell", "--version").strip())
    shell = subprocess.Popen(
        ["gnome-shell", "--headless", "--wayland", "--no-x11",
         *(part for width, height in monitors for part in ("--virtual-monitor", f"{width}x{height}"))],
        stdout=sys.stdout, stderr=sys.stderr,
    )
    SHELL_PROCESS = shell
    wait("GNOME Shell's Wayland socket", lambda: list(runtime.glob("wayland-*")))
    os.environ["WAYLAND_DISPLAY"] = sorted(p.name for p in runtime.glob("wayland-?"))[0]
    return shell


def stop_shell(shell: subprocess.Popen) -> None:
    shell.terminate()
    try:
        shell.wait(timeout=10)
    except subprocess.TimeoutExpired:
        shell.kill()


def open_apps(*titles: str) -> subprocess.Popen:
    return subprocess.Popen([sys.executable, "-c", WINDOWS_APP, *titles], env={**os.environ, **DRAWING})


def main() -> int:
    if not os.environ.get("DBUS_SESSION_BUS_ADDRESS"):
        print("Run this under dbus-run-session.", file=sys.stderr)
        return 2
    shell = start_shell(SIZE)
    apps = None
    try:
        nimble = wait("the extension", lambda: _ready())
        refused_without_the_name()
        print("ok: callers without Nimble's name are refused")

        apps = open_apps(*TITLES)
        wait("three windows", lambda: len(nimble.windows()) == 3)
        # A new window is moved once Mutter places it and it draws its first
        # frame; wait until the frames stop changing before relying on them.
        windows = wait("three settled windows", lambda: _settled(nimble))
        original = {w["id"]: w["frame"] for w in windows}
        assert all(w["shown"] for w in windows), "settled windows are reported as not shown yet"
        displays = json.loads(nimble.call("Displays")[0])
        assert displays and displays[0]["primary"], displays

        # Layout: three columns.
        targets = columns(3, displays[0]["workArea"])
        ordered = [w["id"] for w in sorted(windows, key=lambda w: w["id"])]
        wanted = dict(zip(ordered, targets))
        for window, frame in wanted.items():
            nimble.call("Move", "(tiiii)", window, frame["x"], frame["y"], frame["width"], frame["height"])
        def tiled():
            now = {w["id"]: w["frame"] for w in nimble.windows()}
            return all(near(now[window], frame) for window, frame in wanted.items())
        try:
            wait("three tiled columns", tiled)
        except AssertionError:
            for window in nimble.windows():
                print(f"window {window['id']}: frame {window['frame']}, wanted {wanted.get(window['id'])}, "
                      f"minimised {window['minimised']}, resizable {window['resizable']}")
            print(f"work area {displays[0]['workArea']}")
            raise
        print("ok: three windows tile into columns")

        # Scrolling: a side window runs off the right edge and stays there, and
        # the window behind the others comes to the front without the focus.
        area = displays[0]["workArea"]
        hanging = {"x": area["x"] + area["width"] - 120, "y": area["y"],
                   "width": area["width"] * 3 // 4, "height": area["height"]}
        side = ordered[2]
        nimble.call("Move", "(tiiii)", side, hanging["x"], hanging["y"], hanging["width"], hanging["height"])
        wait("a window hanging off the edge", lambda: near(
            next(w["frame"] for w in nimble.windows() if w["id"] == side), hanging))
        nimble.call("Focus", "(t)", side)
        wait("the side window's focus", lambda: nimble.call("Focused")[0] == side)
        # The extension lists windows from the back to the front.
        back = nimble.windows()[0]["id"]
        assert back != side
        nimble.call("Raise", "(t)", back)
        wait("the raised window", lambda: nimble.windows()[-1]["id"] == back)
        assert nimble.call("Focused")[0] == side, "raising a window moved the focus"
        print("ok: a window hangs off the edge, and raising one keeps the focus")

        assert nimble.call("ButtonHeld") == (False,)
        mouse = Mouse(nimble)
        mouse.press(True)
        mouse.press(False)
        print("ok: Nimble knows when a mouse button is held")

        spot = (area["x"] + area["width"] // 3, area["y"] + area["height"] // 3)
        # The pointer starts in the top-left corner, held by the hot corner's
        # pressure barrier, which the first move alone does not get past.
        start = nimble.call("Pointer")
        nimble.call("MovePointer", "(ii)", *spot)
        try:
            wait("the pointer Nimble moved", lambda: nimble.call("Pointer") == spot)
        except AssertionError as error:
            raise AssertionError(
                f"{error} It was at {start}, Nimble moved it to {spot}, and it is at {nimble.call('Pointer')}."
            ) from None
        print("ok: Nimble moves the pointer")

        # Highlight: Nimble sends #rrggbbaa. The extension fails the call when
        # St's theme node reads the border as transparent, so success means
        # the border is drawn.
        frame = wanted[ordered[0]]
        for colour in ("#3584e4ff", "#ff880080", "#3584e4"):
            nimble.call("Highlight", "(biiiiiis)", True, frame["x"], frame["y"],
                        frame["width"], frame["height"], 4, 8, colour)
        try:
            nimble.call("Highlight", "(biiiiiis)", True, 0, 0, 10, 10, 2, 0, "red")
            raise AssertionError("the extension accepted a colour that is not #rrggbb")
        except RuntimeError as error:
            assert "not a #rrggbb colour" in str(error), error
        nimble.call("Highlight", "(biiiiiis)", False, 0, 0, 0, 0, 0, 0, "#3584e4ff")
        print("ok: the highlight draws a visible border")

        # Workspace switch: hide two windows, then show them again.
        hidden = [w["id"] for w in windows[1:]]
        for window in hidden:
            nimble.call("SetMinimised", "(tb)", window, True)
        wait("hidden windows", lambda: all(w["minimised"] for w in nimble.windows() if w["id"] in hidden))
        assert all(w["hiddenByNimble"] == (w["id"] in hidden) for w in nimble.windows())
        nimble.call("Focus", "(t)", windows[0]["id"])
        for window in hidden:
            nimble.call("SetMinimised", "(tb)", window, False)
        wait("shown windows", lambda: not any(w["minimised"] for w in nimble.windows()))
        assert not any(w["hiddenByNimble"] for w in nimble.windows())
        # Focus takes effect outside any input event, as from the command line.
        nimble.call("Focus", "(t)", windows[1]["id"])
        wait("the focused window", lambda: nimble.call("Focused")[0] == windows[1]["id"])
        print("ok: Workspace switching minimises and restores windows")

        # GNOME turns extensions off on the lock screen unless they ask to
        # stay; if this one went off, its hidden windows would all come back.
        nimble.call("SetMinimised", "(tb)", hidden[0], True)
        wait("a hidden window", lambda: any(w["minimised"] for w in nimble.windows()))
        wait("windows to settle before locking", lambda: _settled(nimble))
        before = {w["id"]: (w["frame"], w["minimised"], w["hiddenByNimble"]) for w in nimble.windows()}
        assert nimble.call("Locked") == (False,)
        assert not nimble.signals("Unlocked")
        screen_saver("Lock")
        wait("the lock screen", lambda: nimble.call("Locked") == (True,))
        time.sleep(1)
        locked = {w["id"]: (w["frame"], w["minimised"], w["hiddenByNimble"]) for w in nimble.windows()}
        assert locked == before, f"locking changed {before} to {locked}"
        screen_saver("SetActive", "false")
        wait("the unlocked desktop", lambda: nimble.call("Locked") == (False,))
        wait("word of the unlock", lambda: nimble.signals("Unlocked"))
        after = {w["id"]: (w["frame"], w["minimised"], w["hiddenByNimble"]) for w in nimble.windows()}
        assert after == before, f"unlocking changed {before} to {after}"
        print("ok: locking the screen leaves every window alone")

        # Extension off puts everything back; on again answers again.
        gnome("gnome-extensions", "disable", UUID)
        nimble.close()
        gnome("gnome-extensions", "enable", UUID)
        nimble = wait("the extension after turning it on", lambda: _ready())
        def restored():
            now = nimble.windows()
            return not any(w["minimised"] for w in now) and all(near(w["frame"], original[w["id"]], 8) for w in now)
        wait("windows back where they started", restored)
        print("ok: turning the extension off puts every window back")

        # A killed Nimble leaves its hidden window reachable for the next one.
        nimble.call("SetMinimised", "(tb)", hidden[0], True)
        nimble.kill()
        nimble = wait("a new Nimble", lambda: _ready())
        survivor = [w for w in nimble.windows() if w["id"] == hidden[0]]
        assert survivor and survivor[0]["minimised"], "the hidden window vanished or moved"
        # The next Nimble restores what the killed one hid, without knowing it.
        nimble.call("Restore")
        wait("the hidden window after a crash", lambda: not any(w["minimised"] for w in nimble.windows()))
        print("ok: windows survive a killed Nimble")
        nimble.close()
        return 0
    finally:
        if apps:
            apps.terminate()
        stop_shell(shell)


class Mouse:
    """Moves and clicks the pointer through Mutter's remote desktop."""

    NAME = "org.gnome.Mutter.RemoteDesktop"
    LEFT = 0x110

    def __init__(self, nimble: Nimble) -> None:
        from gi.repository import Gio

        self.nimble = nimble
        self.bus = Gio.bus_get_sync(Gio.BusType.SESSION)
        (self.session,) = self._call("/org/gnome/Mutter/RemoteDesktop", self.NAME, "CreateSession").unpack()
        self._notify("Start")

    def _call(self, path: str, interface: str, method: str, body=None):
        return self.bus.call_sync(self.NAME, path, interface, method, body, None, 0, 5000)

    def _notify(self, method: str, signature: str = "", *args) -> None:
        from gi.repository import GLib

        body = GLib.Variant(signature, args) if signature else None
        self._call(self.session, f"{self.NAME}.Session", method, body)

    def press(self, down: bool) -> None:
        self._notify("NotifyPointerButton", "(ib)", self.LEFT, down)
        wait("the mouse button", lambda: self.nimble.call("ButtonHeld") == (down,))

    def move(self, x: int, y: int) -> None:
        def there() -> bool:
            at = self.nimble.call("Pointer")
            if at != (x, y):
                self._notify("NotifyPointerMotionRelative", "(dd)", float(x - at[0]), float(y - at[1]))
            return at == (x, y)
        wait(f"the pointer at {x}, {y}", there)

    def click(self, x: int, y: int) -> None:
        self.move(x, y)
        self.press(True)
        self.press(False)


_last_frames: dict | None = None


def _settled(nimble: Nimble):
    """The windows, once their frames match the previous look."""
    global _last_frames
    time.sleep(0.3)
    windows = nimble.windows()
    frames = {w["id"]: w["frame"] for w in windows}
    settled = frames == _last_frames and all(f["width"] > 1 for f in frames.values())
    _last_frames = frames
    return windows if settled else None


def _ready():
    nimble = Nimble()
    try:
        protocol, _version = nimble.call("Version")
        assert protocol == 1, protocol
        return nimble
    except Exception:
        nimble.kill()
        raise


if __name__ == "__main__":
    sys.exit(main())
