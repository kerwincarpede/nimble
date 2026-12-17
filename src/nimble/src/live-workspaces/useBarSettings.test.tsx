import { emit } from "@tauri-apps/api/event";
import { act, renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { describe, expect, it } from "vitest";
import { ToastProvider } from "../app/toasts";
import { HISENSE, mockBarSettings, ownerSetup } from "../test/mockBarSettings";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import { mockCommands } from "../test/mockCommands";
import { useBarSettings } from "./useBarSettings";

const wrapper = ({ children }: { children: ReactNode }) => <ToastProvider>{children}</ToastProvider>;

function open() {
  return renderHook(() => useBarSettings(""), { wrapper });
}

const hisense = (status: ReturnType<typeof useBarSettings>["status"]) => status?.displays.find(({ id }) => id === HISENSE.id);

describe("useBarSettings", () => {
  it("saves the theme, its colours and its window focus, and reads them back from the backend", async () => {
    const bar = mockBarSettings(ownerSetup());
    mockCommands({ bar_settings: bar.handler });
    const first = open();
    await waitFor(() => expect(first.result.current.status?.theme).toBe("monolith"));
    await act(() => first.result.current.save({ theme: "ember" }));
    await act(() => first.result.current.save({ palette: { theme: "ember", name: "Garnet" } }));
    await act(() => first.result.current.save({ focus: { theme: "ember", overrides: { width: 5, motion: "jump" } } }));
    first.unmount();

    const second = open();
    await waitFor(() => expect(second.result.current.status).toMatchObject({ theme: "ember", palettes: { ember: "Garnet" } }));
    expect(second.result.current.status?.focus.ember.overrides).toEqual({ width: 5 });
    expect(second.result.current.status?.focus.monolith.overrides).toEqual({});
    expect(hisense(second.result.current.status)?.bars[0].display.preset).toMatchObject({ skin: "ember" });
  });

  it("shows a change before the backend answers, and goes back when it is refused", async () => {
    const bar = mockBarSettings(ownerSetup());
    let refuse: ((reason: string) => void) | undefined;
    mockCommands({
      bar_settings: (request) => request.theme ? new Promise((_, reject) => { refuse = reject; }) as never : bar.handler(request),
    });
    const { result } = open();
    await waitFor(() => expect(result.current.status).not.toBeNull());
    let saving: Promise<unknown> = Promise.resolve();
    act(() => { saving = result.current.save({ theme: "ember" }); });
    expect(result.current).toMatchObject({ busy: true, status: { theme: "ember" } });
    expect(hisense(result.current.status)?.bars[0].display.preset).toMatchObject({ skin: "ember" });
    await waitFor(() => expect(refuse).toBeDefined());
    await act(async () => {
      refuse?.("settings.toml can’t be saved.");
      expect(await saving).toBeNull();
    });
    await waitFor(() => expect(result.current).toMatchObject({ busy: false, failed: true, status: { theme: "monolith" } }));
  });

  it("shows a widget's new side, and keeps one where it is when its saved side isn't offered, before the backend answers", async () => {
    const setup = ownerSetup();
    const bar = mockBarSettings({ ...setup, displays: [setup.displays[0], {
      ...HISENSE, notch: "notch", widgets: [{ id: "workspaces", enabled: true, zone: "start" }, { id: "battery", enabled: true, zone: "start" }],
    }] });
    mockCommands({ bar_settings: (request) => request.display ? new Promise(() => {}) as never : bar.handler(request) });
    const { result } = open();
    await waitFor(() => expect(result.current.status).not.toBeNull());
    const widget = (id: string) => {
      const row = hisense(result.current.status)!.whatShows.find((entry) => entry.id === id)!;
      return { zone: row.zone, saved: row.saved };
    };
    expect(widget("workspaces")).toEqual({ zone: "centre", saved: "start" });
    act(() => void result.current.save({ display: { id: HISENSE.id, widgets: [{ id: "cpu", enabled: true, zone: "start" }, { id: "clock", enabled: true, zone: "centre" }, { id: "workspaces", enabled: true, zone: "start" }, { id: "battery", enabled: true }] } }));
    expect(widget("cpu")).toEqual({ zone: "start", saved: "start" });
    expect(widget("clock")).toEqual({ zone: "centre", saved: "centre" });
    expect(widget("workspaces")).toEqual({ zone: "centre", saved: "start" });
    expect(widget("battery")).toEqual({ zone: "start", saved: undefined });
  });

  it("changes one display's position, notch and widgets", async () => {
    const bar = mockBarSettings(ownerSetup());
    mockCommands({ bar_settings: bar.handler });
    const { result } = open();
    await waitFor(() => expect(result.current.status).not.toBeNull());
    const before = result.current.status!.displays.find(({ id }) => id !== HISENSE.id);

    await act(() => result.current.save({ display: { id: HISENSE.id, position: "left" } }));
    expect(hisense(result.current.status)?.using).toEqual({ position: "left", side: "left" });
    expect(hisense(result.current.status)?.bars[0].display).toMatchObject({ layout: "rail-left", shape: { side: "left" } });
    await act(() => result.current.save({ display: { id: HISENSE.id, position: "top", notch: "notch", widgets: [{ id: "clock", enabled: false }] } }));
    expect(hisense(result.current.status)).toMatchObject({ notch: "notch", atNotch: true, whatShowsDiffers: true });
    await act(() => result.current.save({ display: { id: HISENSE.id, resetWidgets: true, notch: "automatic" } }));
    expect(hisense(result.current.status)).toMatchObject({ notch: "automatic", atNotch: false, whatShowsDiffers: false });
    expect(result.current.status!.displays.find(({ id }) => id !== HISENSE.id)).toEqual(before);
  });

  it("reads the settings again when a preset file or the settings change, and not for other files", async () => {
    const bar = mockBarSettings(ownerSetup());
    mockCommands({ bar_settings: bar.handler });
    const { result } = open();
    await waitFor(() => expect(result.current.status?.presets.some(({ id }) => id === "neon")).toBe(false));

    bar.replace({ ...bar.setup(), files: [{ id: "neon", name: "Neon", position: "top" }] });
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "r2", file: "tiling" }));
    expect(result.current.status?.presets.some(({ id }) => id === "neon")).toBe(false);
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "r3", file: "presets" }));
    await waitFor(() => expect(result.current.status?.presets.some(({ id }) => id === "neon")).toBe(true));

    bar.replace({ ...bar.setup(), files: [] });
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "r4", file: "settings" }));
    await waitFor(() => expect(result.current.status?.presets.some(({ id }) => id === "neon")).toBe(false));
  });
});
