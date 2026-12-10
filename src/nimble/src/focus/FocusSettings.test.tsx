import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { replaceText } from "../test/replaceText";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HostContext } from "../app/platform";
import { ToastProvider } from "../app/toasts";
import type { RuntimeRequest } from "../runtime/api";
import { resetSettings } from "../runtime/settingStore";
import { mockCommands } from "../test/mockCommands";
import FocusSettings from "./FocusSettings";
import { DEFAULT_HIGHLIGHT, lookOf, rangeFill, type HighlightSupport } from "./highlight";

function start(support: HighlightSupport = { backend: "macos", compositor: null, composited: true }, initial: unknown = undefined, saveFails = false) {
  resetSettings(initial === undefined ? {} : { highlight: initial });
  const calls = mockCommands({
    highlight_request: ({ request }) => {
      if (request.kind !== "support") throw new Error(`Unexpected ${request.kind}`);
      return support;
    },
    runtime_request: ({ request }) => {
      if (request.kind === "setSetting") {
        if (saveFails) throw new Error("settings.toml has a mistake");
        return { revision: "r2" };
      }
      throw new Error(`Unexpected ${request.kind}`);
    },
  });
  render(
    <HostContext.Provider value={{ platform: support.backend === "windows" ? "windows" : support.backend === "macos" ? "macos" : "linux", wayland: support.backend === "wayland" }}>
      <ToastProvider>
        <FocusSettings />
      </ToastProvider>
    </HostContext.Provider>,
  );
  const saved = () => calls
    .filter((call) => call.cmd === "runtime_request")
    .map((call) => (call.payload as { request: RuntimeRequest }).request)
    .filter((request): request is Extract<RuntimeRequest, { kind: "setSetting" }> => request.kind === "setSetting");
  return { calls, saved };
}

const lastSaved = (saved: () => { value: unknown }[]) => { const all = saved(); return all[all.length - 1]?.value as typeof DEFAULT_HIGHLIGHT; };

type Part = "Presets" | "Shape" | "Colour" | "Effects" | "When it shows";

function header(part: Part) {
  return screen.getByRole("button", { name: new RegExp(`^${part}`) });
}

async function show(user: UserEvent, ...parts: Part[]) {
  for (const part of parts) if (header(part).getAttribute("aria-expanded") !== "true") await user.click(header(part));
}

describe("FocusSettings", () => {
  beforeEach(() => {
    localStorage.clear();
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: vi.fn(() => Promise.resolve()) } });
  });

  it("starts off with Frame chosen and turns on from the switch", async () => {
    const user = userEvent.setup();
    const { saved } = start();
    expect(screen.getByText("Off. Turn it on to mark the window you're typing into.")).toBeInTheDocument();
    const on = screen.getByRole("switch", { name: "Highlight the focused window" });
    expect(on).toHaveAttribute("aria-checked", "false");
    expect(within(screen.getByRole("radiogroup", { name: "Presets" })).getByRole("radio", { name: "Frame" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByText("Default")).toBeInTheDocument();
    expect(within(screen.getByRole("radiogroup", { name: "Presets" })).queryByRole("radio", { name: "Custom" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Save as preset" })).toBeNull();
    await user.click(on);
    await waitFor(() => expect(lastSaved(saved)).toEqual({ ...DEFAULT_HIGHLIGHT, enabled: true }));
    expect(on).toHaveAttribute("aria-checked", "true");
    expect(screen.getByText(/^Marks the window you're typing into/)).toBeInTheDocument();
    expect(screen.getByTestId("focus-preview")).toBeInTheDocument();
  });

  it("applies a preset card and shows it in the preview", async () => {
    const user = userEvent.setup();
    const { saved } = start(undefined, { enabled: true });
    const presets = screen.getByRole("radiogroup", { name: "Presets" });
    expect(within(presets).getAllByRole("radio").map((card) => card.getAttribute("aria-label"))).toEqual(["Frame", "Aura", "Spotlight", "Corners", "Tag", "Flash"]);
    await user.click(within(presets).getByRole("radio", { name: "Spotlight" }));
    await waitFor(() => expect(lastSaved(saved)).toMatchObject({ enabled: true, mark: "frame", width: 1, opacity: 60, dimOthers: 45 }));
    expect(within(presets).getByRole("radio", { name: "Spotlight" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByText("Spotlight", { selector: "b" })).toBeInTheDocument();
    expect(within(screen.getByTestId("focus-preview")).getByTestId("highlight-dim")).toBeInTheDocument();
  });

  it("keeps your changes as Custom while you try presets, and goes back to them", async () => {
    const user = userEvent.setup();
    const { saved } = start(undefined, { enabled: true });
    await show(user, "Shape");
    fireEvent.change(screen.getByRole("slider", { name: "Width" }), { target: { value: "7" } });
    await waitFor(() => expect(lastSaved(saved)).toMatchObject({ width: 7, custom: expect.objectContaining({ width: 7 }) }));
    await show(user, "Presets");
    const presets = screen.getByRole("radiogroup", { name: "Presets" });
    expect(within(presets).getByRole("radio", { name: "Custom" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByText("Custom", { selector: "b" })).toBeInTheDocument();
    await user.click(within(presets).getByRole("radio", { name: "Aura" }));
    await waitFor(() => expect(lastSaved(saved)).toMatchObject({ mark: "aura", width: 4 }));
    await user.click(within(presets).getByRole("radio", { name: "Custom" }));
    await waitFor(() => expect(lastSaved(saved)).toMatchObject({ mark: "frame", width: 7 }));
    expect(within(presets).getByRole("radio", { name: "Custom" })).toHaveAttribute("aria-checked", "true");
  });

  it("saves your look as a preset of your own, and deletes it", async () => {
    const user = userEvent.setup();
    const { saved } = start(undefined, { enabled: true, mark: "corners", width: 6 });
    await user.click(screen.getByRole("button", { name: "Save as preset" }));
    const name = screen.getByRole("textbox", { name: "Preset name" });
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Give the preset a name.");
    await replaceText(user, name, "Frame");
    expect(screen.getByRole("alert")).toHaveTextContent(/built-in/);
    await replaceText(user, name, "Bold corners");
    await user.keyboard("{Enter}");
    await waitFor(() => expect(lastSaved(saved).presets).toEqual([{ name: "Bold corners", ...lookOf({ ...DEFAULT_HIGHLIGHT, mark: "corners", width: 6 }) }]));
    expect(await screen.findByText("Saved Bold corners")).toBeInTheDocument();
    const presets = screen.getByRole("radiogroup", { name: "Presets" });
    expect(within(presets).getByRole("radio", { name: "Bold corners" })).toHaveAttribute("aria-checked", "true");
    expect(within(presets).queryByRole("radio", { name: "Custom" })).toBeNull();
    await show(user, "Shape");
    fireEvent.change(screen.getByRole("slider", { name: "Width" }), { target: { value: "8" } });
    await user.click(await screen.findByRole("button", { name: "Save as preset" }));
    await replaceText(user, screen.getByRole("textbox", { name: "Preset name" }), "bold corners");
    expect(screen.getByText("Replaces your preset of the same name.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Replace" }));
    await waitFor(() => expect(lastSaved(saved).presets).toEqual([expect.objectContaining({ name: "bold corners", width: 8 })]));
    await show(user, "Presets");
    await user.click(screen.getByRole("button", { name: "Delete bold corners" }));
    await waitFor(() => expect(lastSaved(saved).presets).toEqual([]));
    expect(within(screen.getByRole("radiogroup", { name: "Presets" })).getByRole("radio", { name: "Custom" })).toHaveAttribute("aria-checked", "true");
  });

  it("closes the name field on Cancel or Escape", async () => {
    const user = userEvent.setup();
    start(undefined, { enabled: true, width: 9 });
    await user.click(screen.getByRole("button", { name: "Save as preset" }));
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("textbox", { name: "Preset name" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Save as preset" }));
    expect(screen.getByRole("textbox", { name: "Preset name" })).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("textbox", { name: "Preset name" })).toBeNull();
  });

  it("draws the preview's mark above the window, so an inside mark stays visible", () => {
    start(undefined, { enabled: true, placement: "inside", dimOthers: 30 });
    const preview = screen.getByTestId("focus-preview");
    const mark = within(preview).getByTestId("highlight-mark");
    const windows = preview.querySelectorAll(".focus-window");
    const focused = windows[windows.length - 1];
    expect(focused.compareDocumentPosition(mark) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(within(preview).getByTestId("focus-window")).toHaveStyle({ left: "70px", top: "58px", width: "270px", height: "160px" });
    expect(mark).toHaveStyle({ left: "70px", top: "58px" });
    const dim = within(preview).getByTestId("highlight-dim");
    expect(dim.compareDocumentPosition(focused) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("fills each slider's track up to its value", async () => {
    const user = userEvent.setup();
    start(undefined, { enabled: true, blend: 25, width: 12, opacity: 10, dimOthers: 60 });
    await show(user, "Shape");
    expect(screen.getByLabelText("Width").style.getPropertyValue("--p")).toBe("100%");
    await show(user, "Colour");
    expect(screen.getByLabelText("Blend").style.getPropertyValue("--p")).toBe("25%");
    expect(screen.getByLabelText("Opacity").style.getPropertyValue("--p")).toBe("0%");
    await show(user, "Effects");
    expect(screen.getByLabelText("Dim other windows").style.getPropertyValue("--p")).toBe("100%");
    expect(rangeFill(5, 5, 5)).toBe(0);
    expect(rangeFill(99, 0, 60)).toBe(100);
  });

  it("tunes every control, and the Frame preset goes back to the default", async () => {
    const user = userEvent.setup();
    const { saved } = start(undefined, { enabled: true });
    await show(user, "Shape");
    await user.click(within(screen.getByRole("radiogroup", { name: "Style" })).getByRole("radio", { name: "Aura" }));
    await waitFor(() => expect(lastSaved(saved).mark).toBe("aura"));
    fireEvent.change(screen.getByRole("slider", { name: "Width" }), { target: { value: "7" } });
    await waitFor(() => expect(lastSaved(saved).width).toBe(7));
    await user.click(within(screen.getByRole("radiogroup", { name: "Placement" })).getByRole("radio", { name: "Inside" }));
    fireEvent.change(screen.getByRole("slider", { name: "Roundness" }), { target: { value: "4" } });
    await show(user, "Colour");
    expect(screen.queryByRole("slider", { name: "Blend" })).toBeNull();
    fireEvent.change(screen.getByRole("slider", { name: "Opacity" }), { target: { value: "50" } });
    expect(screen.queryByLabelText("Custom colour")).toBeNull();
    await user.click(within(screen.getByRole("radiogroup", { name: "Colour" })).getByRole("radio", { name: "Custom" }));
    fireEvent.change(screen.getByLabelText("Custom colour"), { target: { value: "#ff8800" } });
    await show(user, "Effects");
    expect(screen.queryByRole("slider", { name: "Dim other windows" })).toBeNull();
    await user.click(screen.getByRole("switch", { name: "Dim others" }));
    await waitFor(() => expect(lastSaved(saved).dimOthers).toBe(30));
    fireEvent.change(screen.getByRole("slider", { name: "Dim other windows" }), { target: { value: "20" } });
    await user.click(within(screen.getByRole("radiogroup", { name: "Motion" })).getByRole("radio", { name: "Glide" }));
    await show(user, "When it shows");
    await user.click(screen.getByRole("switch", { name: "Signals" }));
    await user.click(screen.getByRole("switch", { name: "Hide in full screen" }));
    await user.click(screen.getByRole("switch", { name: "Hide while moving" }));
    const ignore = screen.getByRole("textbox", { name: "Skip these apps" });
    await replaceText(user, ignore, "Slack, zoom");
    await user.tab();
    const look = { mark: "aura", width: 7, opacity: 50, blend: 0, dimOthers: 20, placement: "inside", motion: "glide", roundness: 4, color: "#ff8800" } as const;
    await waitFor(() => expect(lastSaved(saved)).toEqual({
      ...DEFAULT_HIGHLIGHT,
      enabled: true,
      ...look,
      signals: false,
      hideInFullScreen: false,
      hideWhileMoving: true,
      ignore: ["Slack", "zoom"],
      custom: { ...lookOf(DEFAULT_HIGHLIGHT), ...look },
    }));
    expect(screen.getByText("Custom", { selector: "b" })).toBeInTheDocument();
    await show(user, "Shape");
    await user.click(screen.getByRole("switch", { name: "Match the window's corners" }));
    await waitFor(() => expect(lastSaved(saved).roundness).toBe("auto"));
    expect(screen.queryByRole("slider", { name: "Roundness" })).toBeNull();
    await user.click(screen.getByRole("switch", { name: "Match the window's corners" }));
    await waitFor(() => expect(lastSaved(saved).roundness).toBe(16));
    await show(user, "Effects");
    await user.click(screen.getByRole("switch", { name: "Dim others" }));
    await waitFor(() => expect(lastSaved(saved).dimOthers).toBe(0));
    await show(user, "Presets");
    await user.click(within(screen.getByRole("radiogroup", { name: "Presets" })).getByRole("radio", { name: "Frame" }));
    await waitFor(() => expect(lastSaved(saved)).toMatchObject({ ...lookOf(DEFAULT_HIGHLIGHT), signals: false, ignore: ["Slack", "zoom"] }));
  });

  it("opens with presets and keeps every other part folded to a summary", async () => {
    const user = userEvent.setup();
    start(undefined, { enabled: true, dimOthers: 45, width: 3, ignore: ["Slack"] });
    expect(header("Presets")).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("region", { name: "Presets" })).toBeInTheDocument();
    expect(screen.queryByRole("slider")).toBeNull();
    expect(screen.queryByRole("switch", { name: "Signals" })).toBeNull();
    expect(header("Shape")).toHaveTextContent("Frame · 3 px · Outside");
    expect(header("Colour")).toHaveTextContent("Accent · 100%");
    expect(header("Effects")).toHaveTextContent("Dims others 45% · Jump");
    expect(header("When it shows")).toHaveTextContent("Signals · Not in full screen · Skips 1 app");
    await user.click(header("Presets"));
    expect(header("Presets")).toHaveAttribute("aria-expanded", "false");
    expect(header("Presets")).toHaveTextContent("Custom");
    expect(screen.queryByRole("radiogroup", { name: "Presets" })).toBeNull();
  });

  it("opens several parts at once and folds each on its own", async () => {
    const user = userEvent.setup();
    start(undefined, { enabled: true });
    await show(user, "Shape", "Colour");
    expect(screen.getByRole("slider", { name: "Width" })).toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "Opacity" })).toBeInTheDocument();
    expect(header("Shape")).not.toHaveTextContent("Frame · 2 px");
    await user.click(header("Shape"));
    expect(screen.queryByRole("slider", { name: "Width" })).toBeNull();
    expect(screen.getByRole("slider", { name: "Opacity" })).toBeInTheDocument();
  });

  it("explains the desk colour only when it is chosen", async () => {
    const user = userEvent.setup();
    start(undefined, { enabled: true, color: "desk" });
    await show(user, "Colour");
    expect(screen.getByText(/Uses the Workspace colour/)).toBeInTheDocument();
  });

  it("shows only dimming when there is no mark", async () => {
    const user = userEvent.setup();
    start(undefined, { enabled: true, mark: "none", dimOthers: 40 });
    expect(screen.queryByRole("button", { name: /^Colour/ })).toBeNull();
    expect(header("Effects")).toHaveAttribute("aria-expanded", "false");
    await show(user, "Shape");
    expect(screen.getByRole("radiogroup", { name: "Style" })).toBeInTheDocument();
    expect(screen.queryByRole("slider", { name: "Width" })).toBeNull();
    expect(screen.queryByRole("radiogroup", { name: "Placement" })).toBeNull();
    expect(screen.queryByRole("switch", { name: "Match the window's corners" })).toBeNull();
    expect(screen.getByText(/only dimming under Effects/)).toBeInTheDocument();
    await show(user, "Effects");
    expect(screen.getByRole("slider", { name: "Dim other windows" })).toBeInTheDocument();
    expect(screen.queryByRole("radiogroup", { name: "Motion" })).toBeNull();
  });

  it("remembers which parts are open", async () => {
    const user = userEvent.setup();
    start(undefined, { enabled: true });
    await show(user, "Effects");
    await user.click(header("Presets"));
    expect(localStorage.getItem("nimble.focus.open")).toBe("effects");
    cleanup();
    start(undefined, { enabled: true });
    expect(header("Effects")).toHaveAttribute("aria-expanded", "true");
    expect(header("Presets")).toHaveAttribute("aria-expanded", "false");
    await user.click(header("Effects"));
    cleanup();
    start(undefined, { enabled: true });
    expect(screen.queryAllByRole("button", { expanded: true })).toEqual([]);
  });

  it("ignores parts it doesn't know when remembering", () => {
    localStorage.setItem("nimble.focus.open", "elsewhere,when");
    start(undefined, { enabled: true });
    expect(header("When it shows")).toHaveAttribute("aria-expanded", "true");
    expect(header("Presets")).toHaveAttribute("aria-expanded", "false");
  });

  it("tells the presets apart in their thumbnails", () => {
    start(undefined, { enabled: true });
    const card = (name: string) => within(screen.getByRole("radiogroup", { name: "Presets" })).getByRole("radio", { name });
    expect(within(card("Flash")).getByTestId("motion-cue")).toHaveClass("flash");
    expect(within(card("Frame")).queryByTestId("motion-cue")).toBeNull();
    expect(within(card("Spotlight")).getByTestId("highlight-dim")).toBeInTheDocument();
    expect(within(card("Frame")).queryByTestId("highlight-dim")).toBeNull();
    expect(within(card("Flash")).getByTestId("highlight-mark")).toHaveStyle({ "--hl-w": "4px" });
    expect(within(card("Frame")).getByTestId("highlight-mark")).toHaveStyle({ "--hl-w": "2px" });
    expect(within(card("Corners")).getByTestId("highlight-mark").querySelectorAll(".hl-c")).toHaveLength(4);
    expect(within(card("Tag")).getByTestId("highlight-mark").querySelector(".hl-tab")).not.toBeNull();
  });

  it("shows a glide in the Custom thumbnail", () => {
    start(undefined, { enabled: true, motion: "glide" });
    const custom = within(screen.getByRole("radiogroup", { name: "Presets" })).getByRole("radio", { name: "Custom" });
    expect(within(custom).getByTestId("motion-cue")).toHaveClass("glide");
  });

  it("moves focus in the preview to show the motion, and again when the motion changes", async () => {
    const user = userEvent.setup();
    const { saved } = start(undefined, { enabled: true });
    const preview = screen.getByTestId("focus-preview");
    expect(within(preview).getByTestId("focus-window")).toHaveStyle({ left: "70px", top: "58px" });
    await user.click(screen.getByRole("button", { name: "Move focus" }));
    expect(within(preview).getByTestId("focus-window")).toHaveStyle({ left: "236px", top: "26px" });
    expect(within(preview).getByTestId("highlight-mark")).toHaveStyle({ left: "234px", top: "24px" });
    await show(user, "Effects");
    await user.click(within(screen.getByRole("radiogroup", { name: "Motion" })).getByRole("radio", { name: "Flash" }));
    await waitFor(() => expect(lastSaved(saved).motion).toBe("flash"));
    expect(within(preview).getByTestId("focus-window")).toHaveStyle({ left: "70px", top: "58px" });
    expect(within(preview).getByTestId("highlight-mark")).toHaveClass("hl-flash");
    await user.click(within(screen.getByRole("radiogroup", { name: "Motion" })).getByRole("radio", { name: "Jump" }));
    await waitFor(() => expect(lastSaved(saved).motion).toBe("jump"));
    expect(within(preview).getByTestId("focus-window")).toHaveStyle({ left: "70px", top: "58px" });
  });

  it("scales the preview's windows to its size once measured", () => {
    const callbacks: (() => void)[] = [];
    const resize = () => callbacks.forEach((callback) => callback());
    vi.stubGlobal("ResizeObserver", class {
      constructor(callback: () => void) {
        callbacks.push(callback);
      }
      observe() {}
      disconnect() {}
    });
    const width = vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(0);
    const height = vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(0);
    try {
      start(undefined, { enabled: true });
      expect(screen.queryByTestId("focus-window")).toBeNull();
      width.mockReturnValue(223);
      height.mockReturnValue(130);
      act(() => resize());
      expect(screen.getByTestId("focus-window")).toHaveStyle({ left: "35px", top: "29px", width: "135px", height: "80px" });
      act(() => resize());
      expect(screen.getByTestId("focus-window")).toHaveStyle({ width: "135px" });
    } finally {
      vi.unstubAllGlobals();
      width.mockRestore();
      height.mockRestore();
    }
  });

  it("goes back and says why when a save fails", async () => {
    const user = userEvent.setup();
    start(undefined, undefined, true);
    const on = screen.getByRole("switch", { name: "Highlight the focused window" });
    await user.click(on);
    expect(await screen.findByText(/Couldn't save/)).toBeInTheDocument();
    expect(on).toHaveAttribute("aria-checked", "false");
  });

  it("offers the running Wayland compositor's snippet to copy", async () => {
    const user = userEvent.setup();
    const writeText = vi.spyOn(navigator.clipboard, "writeText");
    start({ backend: "wayland", compositor: "hyprland", composited: true });
    const snippet = await screen.findByRole("region", { name: "Hyprland snippet" });
    expect(within(snippet).getByText(/col\.active_border/)).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Highlight the focused window" })).toBeDisabled();
    await user.click(within(snippet).getByRole("button", { name: "Copy" }));
    expect(writeText).toHaveBeenCalledWith(expect.stringContaining("border_size = 2"));
  });

  it("explains where nothing can be drawn", async () => {
    start({ backend: "wayland", compositor: "other", composited: true });
    expect(await screen.findByText(/Wayland doesn't let apps draw over other windows/)).toBeInTheDocument();
  });

  it("notes a system where the highlight is unsupported", async () => {
    start({ backend: "none", compositor: null, composited: false });
    expect(await screen.findByText("The focus highlight isn't available on this system.")).toBeInTheDocument();
  });

  it("says which highlight settings GNOME's extension draws", async () => {
    start({ backend: "gnome", compositor: null, composited: true });
    expect(await screen.findByText(/Nimble's extension draws a plain border/)).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Highlight the focused window" })).not.toBeDisabled();
  });

  it("notes that X11 without a compositor draws solid", async () => {
    start({ backend: "x11", compositor: null, composited: false });
    expect(await screen.findByText(/drawn solid/)).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Highlight the focused window" })).not.toBeDisabled();
  });

  it.each<{ support: HighlightSupport; text: string; bundleId: boolean }>([
    {
      support: { backend: "macos", compositor: null, composited: true },
      text: "One per line: a bundle ID, program name or window class. Dialogs and system prompts are always skipped.",
      bundleId: true,
    },
    {
      support: { backend: "windows", compositor: null, composited: true },
      text: "One per line: a program name, such as Code.exe. Dialogs and system prompts are always skipped.",
      bundleId: false,
    },
    {
      support: { backend: "x11", compositor: null, composited: true },
      text: "One per line: a window class. Dialogs and system prompts are always skipped.",
      bundleId: false,
    },
    {
      support: { backend: "wayland", compositor: "hyprland", composited: true },
      text: "One per line: a window class. Dialogs and system prompts are always skipped.",
      bundleId: false,
    },
  ])("shows platform-appropriate Skip these apps guidance on $support.backend", async ({ support, text, bundleId }) => {
    const user = userEvent.setup();
    start(support);
    await show(user, "When it shows");
    expect(screen.getByText(text)).toBeInTheDocument();
    if (bundleId) expect(screen.getByText(/bundle ID/)).toBeInTheDocument();
    else expect(screen.queryByText(/bundle ID/)).not.toBeInTheDocument();
  });
});
