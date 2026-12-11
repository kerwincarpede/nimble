#!/usr/bin/env python3
"""Checks the Workspace bar's side of Nimble's GNOME extension.

Run it the way `gnome_shell_check.py` runs:

    dbus-run-session -- python3 .github/scripts/gnome_shell_bar_check.py

Two virtual displays, the second below and to the right of the first. It
checks, the way Nimble calls the extension:

- a surface that asks for its space gets it, once, and gives it back;
- a bar sits below GNOME's top bar, as a dock that Alt+Tab leaves out, and
  takes its strip off its own display's work area only;
- the bar never takes the keyboard by opening or by a click;
- an open panel covers windows without moving them and takes the keyboard;
- closing the panel, or clicking empty desktop, GNOME's top bar or another
  window, hands the keyboard back, and the click still reaches its window;
- a fullscreen window is reported and leaves the reserved space alone;
- closing the bar, quitting Nimble or turning the extension off gives the
  space back.
"""

from __future__ import annotations

import json
import os
import sys

import gnome_shell_check as shell_check
from gnome_shell_check import UUID, Mouse, Nimble, gnome, near, open_apps, start_shell, stop_shell, wait

FIRST, SECOND = (1280, 800), (1024, 600)
BELOW = (128, 800)
APPS = ["Nimble check A", "Nimble check B"]
BAR, OTHER_BAR = "Workspace bar 1", "Workspace bar 2"
HEIGHT = 40
PANEL = 320


def place_below() -> None:
    """Puts the second display below and to the right of the first."""
    from gi.repository import Gio, GLib

    name, path = "org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig"
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    state = bus.call_sync(name, path, name, "GetCurrentState", None, None, 0, 5000).unpack()
    serial, monitors = state[0], state[1]
    size = {(m[0], mode[0]): (mode[1], mode[2]) for m in monitors for mode in m[1] if mode[6].get("is-current")}
    logical = [
        (*((0, 0) if wh == FIRST else BELOW), 1.0, 0, wh == FIRST, [(spec[0], mode, {})])
        for (spec, mode), wh in size.items()
    ]
    body = GLib.Variant("(uua(iiduba(ssa{sv}))a{sv})", (serial, 1, logical, {}))
    bus.call_sync(name, path, name, "ApplyMonitorsConfig", body, None, 0, 5000)


def frame(x: int, y: int, width: int, height: int) -> dict:
    return {"x": x, "y": y, "width": width, "height": height}


class Desk:
    """What Nimble sees, read afresh on every look."""

    def __init__(self, nimble: Nimble) -> None:
        self.nimble = nimble

    def displays(self) -> list[dict]:
        return json.loads(self.nimble.call("Displays")[0])

    def window(self, title: str) -> dict | None:
        windows = json.loads(self.nimble.call("Windows")[0])
        return next((w for w in windows if w["title"] == title), None)

    def focused(self) -> str:
        (window,) = self.nimble.call("Focused")
        windows = json.loads(self.nimble.call("Windows")[0])
        return next((w["title"] for w in windows if w["id"] == window), "")

    def focus(self, title: str) -> None:
        self.nimble.call("Focus", "(t)", self.window(title)["id"])
        wait(f"the focus on {title}", lambda: self.focused() == title)

    def place(self, title: str, at: dict, strip: dict | None, keyboard: bool) -> None:
        strip = strip or frame(0, 0, 0, 0)
        self.nimble.call("PlaceBar", "(s(iiii)(iiii)b)", title, *(tuple(r.values()) for r in (at, strip)), keyboard)

    def areas(self) -> list[dict]:
        return [display["workArea"] for display in self.displays()]


def main() -> int:
    if not os.environ.get("DBUS_SESSION_BUS_ADDRESS"):
        print("Run this under dbus-run-session.", file=sys.stderr)
        return 2
    shell = start_shell(FIRST, SECOND)
    apps = None
    try:
        nimble = wait("the extension", shell_check._ready)
        desk = Desk(nimble)
        place_below()
        wait("the second display below", lambda: desk.displays()[1]["frame"] == frame(*BELOW, *SECOND))
        free = desk.areas()
        top = free[0]["y"]
        assert top > 0 and free[1] == frame(*BELOW, *SECOND), free
        taken = [frame(0, top + HEIGHT, FIRST[0], FIRST[1] - top - HEIGHT), free[1]]
        mouse = Mouse(nimble)

        # The older call, which Nimble uses for its menus.
        nimble.call("open", "", "Surface", FIRST[0], HEIGHT)
        wait("a surface", lambda: desk.window("Surface"))
        nimble.call("PlaceSurface", "(siiiibb)", "Surface", 0, top, FIRST[0], HEIGHT, True, False)
        wait("the surface's reserved space", lambda: desk.areas() == taken)
        nimble.call("ReleaseSurface", "(s)", "Surface")
        wait("the surface's space back", lambda: desk.areas() == free)
        nimble.call("shut", "", "Surface")
        wait("the surface to close", lambda: not desk.window("Surface"))
        print("ok: a surface reserves its space once and gives it back")

        apps = open_apps(*APPS)
        wait("two windows", lambda: all(desk.window(title) and desk.window(title)["shown"] for title in APPS))
        left, right = frame(0, 200, 500, 400), frame(600, 200, 500, 400)
        for title, at in zip(APPS, (left, right)):
            nimble.call("Move", "(tiiii)", desk.window(title)["id"], *at.values())
        wait("two placed windows", lambda: near(desk.window(APPS[0])["frame"], left)
             and near(desk.window(APPS[1])["frame"], right))
        desk.focus(APPS[0])

        # Nimble asks before its window is up, as it does when it starts.
        row = frame(0, top, FIRST[0], HEIGHT)
        desk.place(BAR, row, row, False)
        assert desk.areas() == free, "a bar that is not open yet took space"
        nimble.call("open", "", BAR, FIRST[0], HEIGHT)
        wait("the bar below GNOME's top bar", lambda: desk.window(BAR) and desk.window(BAR)["frame"] == row)
        wait("the bar's reserved space", lambda: desk.areas() == taken)
        assert desk.window(BAR)["normal"] is False, "Alt+Tab would show the bar"
        assert [d["clearArea"] for d in desk.displays()] == free, desk.displays()
        wait("the keyboard to stay with the app", lambda: desk.focused() == APPS[0])
        print("ok: the bar sits below GNOME's top bar and takes its space once")

        second = frame(*BELOW, SECOND[0], HEIGHT)
        both = [taken[0], frame(BELOW[0], BELOW[1] + HEIGHT, SECOND[0], SECOND[1] - HEIGHT)]
        nimble.call("open", "", OTHER_BAR, SECOND[0], HEIGHT)
        desk.place(OTHER_BAR, second, second, False)
        wait("the second bar", lambda: desk.window(OTHER_BAR) and desk.window(OTHER_BAR)["frame"] == second)
        wait("the second bar's space on its own display", lambda: desk.areas() == both)
        assert [d["clearArea"] for d in desk.displays()] == free, desk.displays()
        nimble.call("shut", "", OTHER_BAR)
        wait("the second bar's space back", lambda: desk.areas() == taken)
        print("ok: each display gives up space to its own bar only")

        mouse.click(FIRST[0] // 2, top + HEIGHT // 2)
        assert desk.focused() == APPS[0], "a click on the bar took the keyboard"

        # A panel: the window grows, the reserved strip does not.
        panel = frame(0, top, FIRST[0], PANEL)

        def open_panel() -> None:
            desk.focus(APPS[0])
            desk.place(BAR, panel, row, True)
            wait("an open panel with the keyboard",
                 lambda: desk.window(BAR)["frame"] == panel and desk.focused() == BAR)
            assert desk.areas() == taken, "an open panel moved the windows"

        def close_panel() -> None:
            desk.place(BAR, row, row, False)
            wait("the closed panel", lambda: desk.window(BAR)["frame"] == row)

        def told(count: int, title: str) -> bool:
            return (desk.window(title)["id"],) in nimble.signals("FocusChanged")[count:]

        open_panel()
        close_panel()
        wait("the keyboard back after closing", lambda: desk.focused() == APPS[0])

        for what, at in (("empty desktop", (FIRST[0] - 40, FIRST[1] - 60)), ("GNOME's top bar", (200, top // 2))):
            open_panel()
            before = len(nimble.signals("FocusChanged"))
            mouse.click(*at)
            wait(f"the keyboard back after a click on {what}", lambda: desk.focused() == APPS[0])
            wait("word of it", lambda: told(before, APPS[0]))
            close_panel()
            assert desk.focused() == APPS[0]

        # One click beside the panel is enough to use the window it lands on.
        open_panel()
        mouse.click(850, 500)
        wait("the clicked window's focus", lambda: desk.focused() == APPS[1])
        close_panel()
        assert desk.focused() == APPS[1], "closing the panel took the keyboard from the clicked window"
        # A late resize of an open panel leaves the keyboard where the user put it.
        open_panel()
        desk.focus(APPS[1])
        desk.place(BAR, {**panel, "height": PANEL - 40}, row, True)
        wait("the resized panel", lambda: desk.window(BAR)["frame"]["height"] == PANEL - 40)
        assert desk.focused() == APPS[1], "resizing a panel took the keyboard back"
        close_panel()
        print("ok: a panel takes the keyboard and hands it back")

        # Fullscreen: told to Nimble, and nothing behind moves.
        def fullscreen() -> None:
            gnome("gapplication", "action", "io.github.kerwincarpede.NimbleCheck", "fullscreen", f"'{APPS[1]}'")

        fullscreen()
        wait("the fullscreen display", lambda: [d["fullscreen"] for d in desk.displays()] == [True, False])
        assert desk.areas() == taken, "a fullscreen window changed the space for the others"
        fullscreen()
        wait("the display after fullscreen", lambda: not desk.displays()[0]["fullscreen"])
        assert desk.areas() == taken
        assert desk.window(BAR)["frame"] == row
        print("ok: a fullscreen window leaves the reserved space alone")

        # With no window left to return to, the bar still lets go.
        for title in APPS:
            nimble.call("SetMinimised", "(tb)", desk.window(title)["id"], True)
        wait("an empty desktop", lambda: desk.focused() not in APPS)
        desk.place(BAR, panel, row, True)
        wait("the keyboard on the bar", lambda: desk.focused() == BAR)
        close_panel()
        wait("no focus", lambda: nimble.call("Focused") == (0,))
        print("ok: the bar lets go of the keyboard on an empty desktop")

        nimble.call("shut", "", BAR)
        wait("the space of a closed bar", lambda: desk.areas() == free)
        nimble.call("open", "", BAR, FIRST[0], HEIGHT)
        wait("the reopened bar", lambda: desk.window(BAR) and desk.areas() == taken)
        nimble.call("ReleaseSurface", "(s)", BAR)
        wait("the space of a released bar", lambda: desk.areas() == free)
        desk.place(BAR, row, row, False)
        wait("the bar again", lambda: desk.areas() == taken)
        print("ok: a closed or released bar gives its space back")

        # Off, then on: GNOME tells Nimble, which places its bars again.
        gnome("gnome-extensions", "disable", UUID)
        wait("the extension to go", lambda: not _answers(nimble))
        before = len(nimble.signals("DisplaysChanged"))
        gnome("gnome-extensions", "enable", UUID)
        wait("word that the extension is back", lambda: len(nimble.signals("DisplaysChanged")) > before)
        assert desk.areas() == free, "turning the extension off kept the bar's space"
        desk.place(BAR, row, row, False)
        wait("the bar after turning the extension on", lambda: desk.areas() == taken)
        nimble.kill()
        nimble = wait("a new Nimble", shell_check._ready)
        wait("the space of a killed Nimble", lambda: Desk(nimble).areas() == free)
        nimble.close()
        print("ok: turning the extension off or losing Nimble frees the space")
        return 0
    finally:
        if apps:
            apps.terminate()
        stop_shell(shell)


def _answers(nimble: Nimble) -> bool:
    try:
        nimble.call("Version")
        return True
    except RuntimeError:
        return False


if __name__ == "__main__":
    sys.exit(main())
