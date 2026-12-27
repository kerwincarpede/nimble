import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { HostContext } from "../../../app/platform";
import { ToastProvider } from "../../../app/toasts";
import type { FocusOverrides, FocusStyle, ThemeFocus } from "../../../bar/api";
import { DEFAULT_HIGHLIGHT, type HighlightSettings, type HighlightSupport } from "../../../focus/highlight";
import { mockCommands } from "../../../test/mockCommands";
import { replaceText } from "../../../test/replaceText";
import { startClock, stopClock } from "../../../test/stoppedClock";
import FocusDialog from "./FocusDialog";

const EMBER: FocusStyle = { mark: "frame", color: "theme", blend: 0, width: 2, opacity: 55, roundness: "auto", placement: "outside", motion: "jump" };
const ACCENT: ThemeFocus["accent"] = { dark: "#f4a259", light: "#b0611a" };
const MAC: HighlightSupport = { backend: "macos", compositor: null, composited: true, autoRadius: 10 };
const ON: HighlightSettings = { ...DEFAULT_HIGHLIGHT, enabled: true };

function start({ overrides = {}, highlight = ON, support = MAC }: { overrides?: FocusOverrides; highlight?: HighlightSettings; support?: HighlightSupport } = {}) {
  mockCommands({ highlight_request: () => support });
  const changes: FocusOverrides[] = [];
  const saved: HighlightSettings[] = [];
  const onClose = vi.fn();
  function Page() {
    const [focus, setFocus] = useState<ThemeFocus>({ defaults: EMBER, overrides, accent: ACCENT });
    const [settings, setSettings] = useState(highlight);
    return <FocusDialog theme={{ id: "ember", name: "Ember" }} focus={focus} highlight={settings} onClose={onClose}
      onChange={(next) => { changes.push(next); setFocus((current) => ({ ...current, overrides: next })); }}
      onHighlight={(next) => { saved.push(next); setSettings(next); return Promise.resolve(true); }} />;
  }
  render(
    <HostContext.Provider value={{ platform: support.backend === "windows" ? "windows" : support.backend === "macos" ? "macos" : "linux", wayland: support.backend === "wayland" }}>
      <ToastProvider><Page /></ToastProvider>
    </HostContext.Provider>,
  );
  return { changes, saved, onClose, last: () => changes[changes.length - 1], lastSaved: () => saved[saved.length - 1] };
}

const group = (name: string) => screen.getByRole("radiogroup", { name });
const pick = (name: string, option: string) => within(group(name)).getByRole("radio", { name: option });
const slide = (name: string, value: number) => fireEvent.change(screen.getByRole("slider", { name }), { target: { value: String(value) } });
const mark = () => within(screen.getByTestId("focus-preview")).getByTestId("highlight-mark");

describe("a theme's window focus", () => {
  afterEach(startClock);

  it("shows the theme's own style, with nothing to reset", async () => {
    const user = userEvent.setup();
    const { onClose } = start();
    expect(screen.getByRole("dialog", { name: "Ember window focus" })).toHaveTextContent("Changes apply to Ember on every display.");
    expect(pick("Colour", "Theme")).toBeChecked();
    expect(screen.getByRole("slider", { name: "Opacity" })).toHaveValue("55");
    expect(mark()).toHaveStyle({ "--hl-color": "var(--light-only, #b0611a) var(--dark-only, #f4a259)", "--hl-o": "0.55" });
    expect(screen.queryByRole("button", { name: /^Use Ember’s/ })).toBeNull();
    expect(screen.getByRole("button", { name: "Reset to Ember" })).toBeDisabled();
    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("sends only what differs from the theme, and each setting goes back on its own", async () => {
    const user = userEvent.setup();
    const { changes, last } = start();
    await user.click(pick("Style", "Aura"));
    await user.click(pick("Placement", "Inside"));
    await user.click(pick("Motion", "Glide"));
    await user.click(pick("Colour", "Accent"));
    expect(pick("Roundness", "Automatic")).toBeChecked();
    expect(screen.queryByRole("slider", { name: "Corner size" })).toBeNull();
    await user.click(pick("Roundness", "Custom"));
    expect(last()).toEqual({ mark: "aura", placement: "inside", motion: "glide", color: "accent", roundness: 16 });
    expect(screen.queryByRole("slider", { name: "Blend" })).toBeNull();
    expect(screen.getByRole("slider", { name: "Corner size" })).toHaveValue("16");
    expect(mark()).toHaveClass("hl-aura", "hl-glide");
    for (const name of ["colour", "style", "roundness", "motion"]) await user.click(screen.getByRole("button", { name: `Use Ember’s ${name}` }));
    expect(last()).toEqual({ placement: "inside" });
    expect(pick("Motion", "Jump")).toHaveFocus();
    expect(pick("Roundness", "Automatic")).toBeChecked();
    const sent = changes.length;
    await user.click(pick("Placement", "Inside"));
    expect(changes).toHaveLength(sent);
    await user.click(screen.getByRole("button", { name: "Reset to Ember" }));
    expect(last()).toEqual({});
    expect(screen.getByRole("button", { name: "Done" })).toHaveFocus();
  });

  it("keeps a corner size when Custom is chosen again", async () => {
    const user = userEvent.setup();
    const { changes } = start({ overrides: { roundness: 8 } });
    await user.click(pick("Roundness", "Custom"));
    expect(changes).toEqual([]);
    expect(screen.getByRole("slider", { name: "Corner size" })).toHaveValue("8");
  });

  it("follows a slider in the preview at once and saves when it rests", () => {
    vi.useFakeTimers();
    try {
      const { changes } = start({ overrides: { roundness: 8 } });
      slide("Opacity", 70);
      slide("Opacity", 80);
      expect(mark()).toHaveStyle({ "--hl-o": "0.8" });
      expect(changes).toEqual([]);
      act(() => vi.advanceTimersByTime(300));
      expect(changes).toEqual([{ opacity: 80, roundness: 8 }]);
      slide("Width", 7);
      slide("Blend", 20);
      slide("Corner size", 4);
      act(() => vi.advanceTimersByTime(300));
      expect(changes).toEqual([{ opacity: 80, roundness: 8 }, { opacity: 80, width: 7, blend: 20, roundness: 4 }]);
    } finally {
      vi.useRealTimers();
    }
  });

  it("keeps a slider's last value when something else is chosen or the dialog closes before it rests", async () => {
    stopClock();
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    const { changes } = start();
    slide("Width", 9);
    await user.click(pick("Style", "Aura"));
    expect(changes).toEqual([{ mark: "aura", width: 9 }]);
    slide("Opacity", 30);
    cleanup();
    expect(changes[1]).toEqual({ mark: "aura", width: 9, opacity: 30 });
  });

  it("starts a custom colour from the theme's and explains the Workspace colour", async () => {
    const user = userEvent.setup();
    const { last } = start();
    expect(screen.queryByLabelText("Custom colour")).toBeNull();
    await user.click(pick("Colour", "Custom"));
    expect(last()).toEqual({ color: "#b0611a" });
    fireEvent.change(screen.getByLabelText("Custom colour"), { target: { value: "#ff5fa2" } });
    await waitFor(() => expect(last()).toEqual({ color: "#ff5fa2" }));
    expect(mark()).toHaveStyle({ "--hl-color": "#ff5fa2" });
    await user.click(pick("Colour", "Workspace"));
    expect(screen.getByText(/Windows without a Workspace use the accent/)).toBeInTheDocument();
  });

  it("moves focus in the preview to show the motion, and again when a glide is chosen", async () => {
    const user = userEvent.setup();
    start();
    const focused = () => within(screen.getByTestId("focus-preview")).getByTestId("focus-window");
    expect(focused()).toHaveStyle({ left: "70px", top: "58px" });
    expect(focused().compareDocumentPosition(mark()) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Move focus" }));
    expect(focused()).toHaveStyle({ left: "236px", top: "26px" });
    expect(mark()).toHaveStyle({ left: "234px", top: "24px" });
    await user.click(pick("Motion", "Glide"));
    expect(focused()).toHaveStyle({ left: "70px", top: "58px" });
  });

  it.each([
    { version: "Windows 10", backend: "windows" as const, roundness: "auto" as const, autoRadius: 0, corners: "2px" },
    { version: "Windows 11", backend: "windows" as const, roundness: "auto" as const, autoRadius: 8, corners: "10px" },
    { version: "GNOME", backend: "gnome" as const, roundness: "auto" as const, autoRadius: 15, corners: "17px" },
    { version: "GNOME", backend: "gnome" as const, roundness: 16, autoRadius: 15, corners: "18px" },
  ])("previews $roundness roundness with the corners of $version", async ({ backend, roundness, autoRadius, corners }) => {
    start({ overrides: { roundness }, support: { backend, compositor: null, composited: true, autoRadius } });
    await waitFor(() => expect(mark()).toHaveStyle({ "--hl-r": corners }));
  });

  it("scales the preview's windows to its size once measured", () => {
    const callbacks: (() => void)[] = [];
    vi.stubGlobal("ResizeObserver", class {
      constructor(callback: () => void) { callbacks.push(callback); }
      observe() {}
      disconnect() {}
    });
    const width = vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(0);
    const height = vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(0);
    try {
      start();
      expect(screen.queryByTestId("focus-window")).toBeNull();
      width.mockReturnValue(223);
      height.mockReturnValue(130);
      act(() => callbacks.forEach((callback) => callback()));
      expect(screen.getByTestId("focus-window")).toHaveStyle({ left: "35px", top: "29px", width: "135px", height: "80px" });
    } finally {
      vi.unstubAllGlobals();
      width.mockRestore();
      height.mockRestore();
    }
  });
});

describe("looks", () => {
  const look = (name: string) => pick("Looks", name);

  it("gives the theme a look, and keeps your own changes while you try others", async () => {
    const user = userEvent.setup();
    const { last } = start();
    expect(look("Frame")).toBeChecked();
    expect(screen.queryByRole("button", { name: "Save look…" })).toBeNull();
    look("Frame").focus();
    await user.keyboard("{ArrowRight}");
    expect(look("Aura")).toHaveFocus();
    expect(last()).toEqual({ mark: "aura", width: 4, opacity: 65 });
    slide("Width", 7);
    expect(look("Your changes")).toBeChecked();
    await user.click(look("Frame"));
    expect(last()).toEqual({});
    await user.click(look("Your changes"));
    expect(last()).toEqual({ mark: "aura", width: 7, opacity: 65 });
  });

  it("saves your changes as a look, replaces one of the same name, deletes it and brings it back", async () => {
    const user = userEvent.setup();
    const { lastSaved } = start({ overrides: { width: 6 } });
    await user.click(screen.getByRole("button", { name: "Save look…" }));
    const name = screen.getByRole("textbox", { name: "Look name" });
    expect(name).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(name).toHaveAccessibleDescription("Give the look a name.");
    await replaceText(user, name, "Frame");
    expect(screen.getByRole("alert")).toHaveTextContent("built-in");
    await replaceText(user, name, "Bold");
    await user.keyboard("{Enter}");
    expect(lastSaved().presets).toEqual([{ name: "Bold", ...EMBER, width: 6 }]);
    expect(look("Bold")).toBeChecked();
    expect(look("Bold")).toHaveFocus();
    expect(screen.queryByRole("radio", { name: "Your changes" })).toBeNull();
    slide("Width", 8);
    await user.click(screen.getByRole("button", { name: "Save look…" }));
    await replaceText(user, screen.getByRole("textbox", { name: "Look name" }), "bold");
    expect(screen.getByText("Replaces your look of the same name.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Replace" }));
    expect(lastSaved().presets).toEqual([{ name: "bold", ...EMBER, width: 8 }]);
    await user.click(screen.getByRole("button", { name: "Delete bold" }));
    expect(lastSaved().presets).toEqual([]);
    expect(look("Your changes")).toHaveFocus();
    const undo = within(screen.getByRole("dialog")).getByRole("button", { name: "Undo deleting bold" });
    expect(screen.getByText("Deleted bold.")).toBeInTheDocument();
    undo.focus();
    await user.keyboard("{Enter}");
    expect(lastSaved().presets).toEqual([{ name: "bold", ...EMBER, width: 8 }]);
    expect(look("bold")).toHaveFocus();
    expect(screen.queryByText("Deleted bold.")).toBeNull();
  });

  it("keeps the keyboard's place when a look is deleted the moment it is saved", async () => {
    const user = userEvent.setup();
    start({ overrides: { width: 6 } });
    await user.click(screen.getByRole("button", { name: "Save look…" }));
    await user.type(screen.getByRole("textbox", { name: "Look name" }), "Bold");
    const deleted = new Promise<void>((resolve) => {
      const saved = new MutationObserver(() => {
        if (!screen.queryByText("Saved Bold")) return;
        saved.disconnect();
        screen.getByRole("button", { name: "Delete Bold" }).click();
        resolve();
      });
      saved.observe(document.body, { childList: true, subtree: true });
    });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await deleted;
    await waitFor(() => expect(look("Your changes")).toBeChecked());
    expect(look("Your changes")).toHaveFocus();
  });

  it("closes only the name field on Escape or Cancel", async () => {
    const user = userEvent.setup();
    const { onClose } = start({ overrides: { width: 9 } });
    for (const leave of [() => user.keyboard("{Escape}"), () => user.click(screen.getByRole("button", { name: "Cancel" }))]) {
      await user.click(screen.getByRole("button", { name: "Save look…" }));
      await leave();
      expect(screen.queryByRole("textbox", { name: "Look name" })).toBeNull();
      expect(screen.getByRole("button", { name: "Save look…" })).toHaveFocus();
    }
    expect(onClose).not.toHaveBeenCalled();
  });
});

describe("when window focus shows", () => {
  it("offers to turn it on when it is off", async () => {
    const user = userEvent.setup();
    const { saved, onClose } = start({ highlight: DEFAULT_HIGHLIGHT });
    await user.click(await screen.findByRole("button", { name: "Turn on" }));
    expect(saved).toEqual([ON]);
    expect(screen.queryByText(/Window focus is off/)).toBeNull();
    expect(screen.getByRole("button", { name: "Done" })).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("saves the switches for every theme, not as part of the look", async () => {
    const user = userEvent.setup();
    const { changes, lastSaved } = start();
    const when = screen.getByRole("region", { name: "When it shows" });
    expect(when).toHaveTextContent("Every theme");
    for (const name of ["Show signals", "Hide in full screen", "Hide while moving"]) await user.click(within(when).getByRole("switch", { name }));
    expect(lastSaved()).toEqual({ ...ON, signals: false, hideInFullScreen: false, hideWhileMoving: true });
    expect(changes).toEqual([]);
  });

  it("saves skipped apps while you type, when you leave the field and when the dialog closes", async () => {
    const user = userEvent.setup();
    const { saved, lastSaved } = start();
    const field = screen.getByRole("textbox", { name: "Skip these apps" });
    expect(field).toHaveAttribute("spellcheck", "false");
    await user.type(field, "Slack{Enter}zoom");
    expect(field).toHaveFocus();
    await waitFor(() => expect(lastSaved()?.ignore).toEqual(["Slack", "zoom"]));
    expect(field).toHaveValue("Slack\nzoom");
    await user.type(field, ", Arc");
    await user.tab();
    expect(lastSaved().ignore).toEqual(["Slack", "zoom", "Arc"]);
    expect(field).toHaveValue("Slack\nzoom\nArc");
    await user.type(field, ", Mail");
    const before = saved.length;
    cleanup();
    expect(saved).toHaveLength(before + 1);
    expect(lastSaved().ignore).toContain("Mail");
  });

  it.each<{ backend: HighlightSupport["backend"]; text: RegExp }>([
    { backend: "macos", text: /an app name, such as Safari, or a bundle ID/ },
    { backend: "windows", text: /such as Code\.exe/ },
    { backend: "x11", text: /One per line: a window class/ },
  ])("says how to name a skipped app on $backend", async ({ backend, text }) => {
    start({ support: { backend, compositor: null, composited: true, autoRadius: 8 } });
    expect(await screen.findByRole("textbox", { name: "Skip these apps" })).toHaveAccessibleDescription(text);
  });
});

describe("where Nimble can't draw every look", () => {
  it("offers the running Wayland compositor's snippet to copy, with this theme's look", async () => {
    const user = userEvent.setup();
    const writeText = vi.spyOn(navigator.clipboard, "writeText");
    start({ highlight: DEFAULT_HIGHLIGHT, overrides: { width: 3 }, support: { backend: "wayland", compositor: "hyprland", composited: true, autoRadius: 6 } });
    const snippet = await screen.findByRole("region", { name: "Hyprland snippet" });
    expect(snippet).toHaveTextContent("col.active_border = rgba(b0611a8c)");
    expect(screen.queryByRole("button", { name: "Turn on" })).toBeNull();
    await user.click(within(snippet).getByRole("button", { name: "Copy" }));
    expect(writeText).toHaveBeenCalledWith(expect.stringContaining("border_size = 3"));
    expect(await screen.findByText("Copied")).toBeInTheDocument();
  });

  it.each<{ support: HighlightSupport; text: RegExp }>([
    { support: { backend: "wayland", compositor: "other", composited: true, autoRadius: 6 }, text: /Wayland doesn’t let apps draw over other windows/ },
    { support: { backend: "none", compositor: null, composited: false, autoRadius: 6 }, text: /isn’t available on this system/ },
    { support: { backend: "gnome", compositor: null, composited: true, autoRadius: 6 }, text: /extension draws a plain border/ },
    { support: { backend: "x11", compositor: null, composited: false, autoRadius: 6 }, text: /drawn solid/ },
  ])("explains $support.backend", async ({ support, text }) => {
    start({ support });
    expect(await screen.findByText(text)).toBeInTheDocument();
  });

  it("says nothing where Nimble follows windows on Wayland", async () => {
    start({ highlight: DEFAULT_HIGHLIGHT, support: { backend: "compositor", compositor: null, composited: true, autoRadius: 6 } });
    expect(await screen.findByRole("button", { name: "Turn on" })).toBeEnabled();
    expect(screen.queryByText(/Wayland/)).toBeNull();
  });
});
