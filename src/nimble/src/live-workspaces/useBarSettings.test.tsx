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
  return renderHook(() => useBarSettings(true, ""), { wrapper });
}

const hisense = (status: ReturnType<typeof useBarSettings>["status"]) => status?.displays.find(({ id }) => id === HISENSE.id);

describe("useBarSettings", () => {
  it("saves a display's preset and reads it back from the backend", async () => {
    const bar = mockBarSettings(ownerSetup());
    mockCommands({ bar_settings: bar.handler });
    const first = open();
    await waitFor(() => expect(hisense(first.result.current.status)?.using.preset).toBe("monolith"));
    expect(hisense(first.result.current.status)?.using.explicit).toBe(false);

    await act(() => first.result.current.save({ display: { id: HISENSE.id, preset: "ember" } }));
    first.unmount();

    const second = open();
    await waitFor(() => expect(hisense(second.result.current.status)?.using.preset).toBe("ember"));
    expect(hisense(second.result.current.status)).toMatchObject({ own: { preset: "ember" }, using: { position: "top", explicit: true } });
    expect(bar.requests).toEqual([{ display: { id: HISENSE.id, preset: "ember" } }]);
  });

  it("returns a display to its default and makes another display's choice the default", async () => {
    const bar = mockBarSettings(ownerSetup());
    mockCommands({ bar_settings: bar.handler });
    const { result } = open();
    await waitFor(() => expect(result.current.status).not.toBeNull());

    await act(() => result.current.save({ display: { id: HISENSE.id, preset: "ember", position: "left" } }));
    expect(hisense(result.current.status)?.using).toMatchObject({ preset: "ember", position: "left", side: "left" });
    expect(hisense(result.current.status)?.bars[0].display).toMatchObject({ layout: "rail-left", shape: { side: "left" } });

    await act(() => result.current.save({ setDefault: HISENSE.id }));
    expect(hisense(result.current.status)).toMatchObject({ using: { preset: "ember", explicit: false }, defaultChoice: { preset: "ember", position: "left" } });
    expect(hisense(result.current.status)?.own).toBeUndefined();

    await act(() => result.current.save({ display: { id: HISENSE.id, preset: "" } }));
    expect(hisense(result.current.status)?.using.preset).toBe("ember");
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
