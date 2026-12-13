import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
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

describe("FocusSettings", () => {
  beforeEach(() => {
    localStorage.clear();
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: vi.fn(() => Promise.resolve()) } });
  });

  it("saves skipped apps while you type, without leaving the field", async () => {
    const user = userEvent.setup();
    const { saved } = start();
    await user.type(screen.getByRole("textbox", { name: "Skip these apps" }), "Slack{Enter}zoom");
    expect(screen.getByRole("textbox", { name: "Skip these apps" })).toHaveFocus();
    await waitFor(() => expect(lastSaved(saved)?.ignore).toEqual(["Slack", "zoom"]));
    expect(screen.getByRole("textbox", { name: "Skip these apps" })).toHaveValue("Slack\nzoom");
  });

  it("saves skipped apps typed just before the page closes", async () => {
    const user = userEvent.setup();
    const { saved } = start();
    await user.type(screen.getByRole("textbox", { name: "Skip these apps" }), "Slack");
    cleanup();
    await waitFor(() => expect(lastSaved(saved)?.ignore).toEqual(["Slack"]));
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
    expect(within(presets).getAllByRole("radio").map((card) => card.getAttribute("aria-label"))).toEqual(["Frame", "Aura"]);
    await user.click(within(presets).getByRole("radio", { name: "Aura" }));
    await waitFor(() => expect(lastSaved(saved)).toMatchObject({ enabled: true, mark: "aura", width: 4, opacity: 65 }));
    expect(within(presets).getByRole("radio", { name: "Aura" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByText("Aura", { selector: "b" })).toBeInTheDocument();
    expect(within(screen.getByTestId("focus-preview")).getByTestId("highlight-mark")).toHaveClass("hl-aura");
  });

  it("moves through the presets with the arrow keys, one tab stop for the group", async () => {
    const user = userEvent.setup();
    const { saved } = start(undefined, { enabled: true });
    const presets = screen.getByRole("radiogroup", { name: "Presets" });
    expect(within(presets).getAllByRole("radio").filter((card) => card.tabIndex === 0)).toEqual([within(presets).getByRole("radio", { name: "Frame" })]);
    within(presets).getByRole("radio", { name: "Frame" }).focus();
    await user.keyboard("{ArrowRight}");
    expect(within(presets).getByRole("radio", { name: "Aura" })).toHaveFocus();
    await waitFor(() => expect(within(presets).getByRole("radio", { name: "Aura" })).toHaveAttribute("aria-checked", "true"));
    await waitFor(() => expect(lastSaved(saved)).toMatchObject({ mark: "aura" }));
  });

  it("keeps your changes as Custom while you try presets, and goes back to them", async () => {
    const user = userEvent.setup();
    const { saved } = start(undefined, { enabled: true });
    fireEvent.change(screen.getByRole("slider", { name: "Width" }), { target: { value: "7" } });
    await waitFor(() => expect(lastSaved(saved)).toMatchObject({ width: 7, custom: expect.objectContaining({ width: 7 }) }));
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
    const { saved } = start(undefined, { enabled: true, mark: "aura", width: 6 });
    await user.click(screen.getByRole("button", { name: "Save as preset" }));
    const name = screen.getByRole("textbox", { name: "Preset name" });
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Give the preset a name.");
    expect(name).toHaveAttribute("aria-invalid", "true");
    expect(name).toHaveAccessibleDescription("Give the preset a name.");
    await replaceText(user, name, "Frame");
    expect(screen.getByRole("alert")).toHaveTextContent(/built-in/);
    await replaceText(user, name, "Bold aura");
    await user.keyboard("{Enter}");
    await waitFor(() => expect(lastSaved(saved).presets).toEqual([{ name: "Bold aura", ...lookOf({ ...DEFAULT_HIGHLIGHT, mark: "aura", width: 6 }) }]));
    expect(await screen.findByText("Saved Bold aura")).toBeInTheDocument();
    const presets = screen.getByRole("radiogroup", { name: "Presets" });
    expect(within(presets).getByRole("radio", { name: "Bold aura" })).toHaveAttribute("aria-checked", "true");
    expect(within(presets).getByRole("radio", { name: "Bold aura" })).toHaveFocus();
    expect(within(presets).queryByRole("radio", { name: "Custom" })).toBeNull();
    fireEvent.change(screen.getByRole("slider", { name: "Width" }), { target: { value: "8" } });
    await user.click(await screen.findByRole("button", { name: "Save as preset" }));
    await replaceText(user, screen.getByRole("textbox", { name: "Preset name" }), "bold aura");
    expect(screen.getByText("Replaces your preset of the same name.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Replace" }));
    await waitFor(() => expect(lastSaved(saved).presets).toEqual([expect.objectContaining({ name: "bold aura", width: 8 })]));
    await user.click(screen.getByRole("button", { name: "Delete bold aura" }));
    await waitFor(() => expect(lastSaved(saved).presets).toEqual([]));
    expect(within(screen.getByRole("radiogroup", { name: "Presets" })).getByRole("radio", { name: "Custom" })).toHaveAttribute("aria-checked", "true");
    expect(within(screen.getByRole("radiogroup", { name: "Presets" })).getByRole("radio", { name: "Custom" })).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(lastSaved(saved).presets).toEqual([expect.objectContaining({ name: "bold aura", width: 8 })]));
    expect(within(screen.getByRole("radiogroup", { name: "Presets" })).getByRole("radio", { name: "bold aura" })).toBeInTheDocument();
  });

  it("closes the name field on Cancel or Escape", async () => {
    const user = userEvent.setup();
    start(undefined, { enabled: true, width: 9 });
    await user.click(screen.getByRole("button", { name: "Save as preset" }));
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("textbox", { name: "Preset name" })).toBeNull();
    expect(screen.getByRole("button", { name: "Save as preset" })).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "Save as preset" }));
    expect(screen.getByRole("textbox", { name: "Preset name" })).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("textbox", { name: "Preset name" })).toBeNull();
    expect(screen.getByRole("button", { name: "Save as preset" })).toHaveFocus();
  });

  it("draws the preview's mark above the window, so an inside mark stays visible", () => {
    start(undefined, { enabled: true, placement: "inside" });
    const preview = screen.getByTestId("focus-preview");
    const mark = within(preview).getByTestId("highlight-mark");
    const windows = preview.querySelectorAll(".focus-window");
    const focused = windows[windows.length - 1];
    expect(focused.compareDocumentPosition(mark) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(within(preview).getByTestId("focus-window")).toHaveStyle({ left: "70px", top: "58px", width: "270px", height: "160px" });
    expect(mark).toHaveStyle({ left: "70px", top: "58px" });
  });

  it("fills each slider's track up to its value", async () => {
    start(undefined, { enabled: true, blend: 25, width: 12, opacity: 10 });
    expect(screen.getByLabelText("Width").style.getPropertyValue("--p")).toBe("100%");
    expect(screen.getByLabelText("Blend").style.getPropertyValue("--p")).toBe("25%");
    expect(screen.getByLabelText("Opacity").style.getPropertyValue("--p")).toBe("0%");
    expect(rangeFill(5, 5, 5)).toBe(0);
    expect(rangeFill(99, 0, 60)).toBe(100);
  });

  it("tunes every control, and the Frame preset goes back to the default", async () => {
    const user = userEvent.setup();
    const { saved } = start(undefined, { enabled: true });
    await user.click(within(screen.getByRole("radiogroup", { name: "Style" })).getByRole("radio", { name: "Aura" }));
    await waitFor(() => expect(lastSaved(saved).mark).toBe("aura"));
    fireEvent.change(screen.getByRole("slider", { name: "Width" }), { target: { value: "7" } });
    await waitFor(() => expect(lastSaved(saved).width).toBe(7));
    await user.click(within(screen.getByRole("radiogroup", { name: "Placement" })).getByRole("radio", { name: "Inside" }));
    fireEvent.change(screen.getByRole("slider", { name: "Roundness" }), { target: { value: "4" } });
    expect(screen.queryByRole("slider", { name: "Blend" })).toBeNull();
    fireEvent.change(screen.getByRole("slider", { name: "Opacity" }), { target: { value: "50" } });
    expect(screen.queryByLabelText("Custom colour")).toBeNull();
    await user.click(within(screen.getByRole("radiogroup", { name: "Colour" })).getByRole("radio", { name: "Custom" }));
    fireEvent.change(screen.getByLabelText("Custom colour"), { target: { value: "#ff8800" } });
    await user.click(within(screen.getByRole("radiogroup", { name: "Motion" })).getByRole("radio", { name: "Glide" }));
    await user.click(screen.getByRole("switch", { name: "Signals" }));
    await user.click(screen.getByRole("switch", { name: "Hide in full screen" }));
    await user.click(screen.getByRole("switch", { name: "Hide while moving" }));
    const ignore = screen.getByRole("textbox", { name: "Skip these apps" });
    await replaceText(user, ignore, "Slack, zoom");
    await user.tab();
    const look = { mark: "aura", width: 7, opacity: 50, blend: 0, placement: "inside", motion: "glide", roundness: 4, color: "#ff8800" } as const;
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
    await user.click(screen.getByRole("switch", { name: "Match the window's corners" }));
    await waitFor(() => expect(lastSaved(saved).roundness).toBe("auto"));
    expect(screen.queryByRole("slider", { name: "Roundness" })).toBeNull();
    await user.click(screen.getByRole("switch", { name: "Match the window's corners" }));
    await waitFor(() => expect(lastSaved(saved).roundness).toBe(16));
    await user.click(within(screen.getByRole("radiogroup", { name: "Presets" })).getByRole("radio", { name: "Frame" }));
    await waitFor(() => expect(lastSaved(saved)).toMatchObject({ ...lookOf(DEFAULT_HIGHLIGHT), signals: false, ignore: ["Slack", "zoom"] }));
  });

  it("shows every part at once, with the preview", () => {
    start(undefined, { enabled: true });
    for (const name of ["Presets", "Shape", "Colour", "Effects", "When it shows"]) expect(screen.getByRole("region", { name })).toBeVisible();
    expect(screen.getByRole("region", { name: "Preview" })).toBeVisible();
  });

  it("explains the desk colour only when it is chosen", async () => {
    start(undefined, { enabled: true, color: "desk" });
    expect(screen.getByText(/Uses the Workspace colour/)).toBeInTheDocument();
  });

  it("tells the presets apart in their thumbnails", () => {
    start(undefined, { enabled: true });
    const card = (name: string) => within(screen.getByRole("radiogroup", { name: "Presets" })).getByRole("radio", { name });
    expect(within(card("Frame")).queryByTestId("motion-cue")).toBeNull();
    expect(within(card("Frame")).getByTestId("highlight-mark")).toHaveStyle({ "--hl-w": "2px" });
    expect(within(card("Aura")).getByTestId("highlight-mark")).toHaveClass("hl-aura");
    expect(within(card("Aura")).getByTestId("highlight-mark")).toHaveStyle({ "--hl-w": "4px" });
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
    await user.click(within(screen.getByRole("radiogroup", { name: "Motion" })).getByRole("radio", { name: "Glide" }));
    await waitFor(() => expect(lastSaved(saved).motion).toBe("glide"));
    expect(within(preview).getByTestId("focus-window")).toHaveStyle({ left: "70px", top: "58px" });
    expect(within(preview).getByTestId("highlight-mark")).toHaveClass("hl-glide");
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

  it("offers the normal controls where Nimble follows windows on Wayland", async () => {
    start({ backend: "compositor", compositor: null, composited: true });
    await waitFor(() => expect(screen.getByRole("switch", { name: "Highlight the focused window" })).toBeEnabled());
    expect(screen.queryByText(/Wayland/)).not.toBeInTheDocument();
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
    start(support);
    expect(screen.getByText(text)).toBeInTheDocument();
    if (bundleId) expect(screen.getByText(/bundle ID/)).toBeInTheDocument();
    else expect(screen.queryByText(/bundle ID/)).not.toBeInTheDocument();
  });
});
