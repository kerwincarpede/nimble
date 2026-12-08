import { mockWindows } from "@tauri-apps/api/mocks";
import { act, cleanup, render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import type { BarState } from "../src/bar/api";
import BarWindow from "../src/bar/BarWindow";
import type { DeviceReading } from "../src/bar/device/api";
import type { SystemReading } from "../src/bar/system/api";
import type { ManagementStatus, NamedWorkspace, WorkspaceState } from "../src/live-workspaces/api";
import DesktopMap from "../src/live-workspaces/map/DesktopMap";
import { mockCommands } from "../src/test/mockCommands";

const displays: ManagementStatus["displays"] = [
  { id: "main", name: "Built-in", builtIn: true, primary: true, workArea: { x: 0, y: 0, width: 1512, height: 945 } },
  { id: "external", name: "External", primary: false, workArea: { x: 1512, y: 0, width: 1920, height: 1080 } },
];

const workspaces: WorkspaceState[] = Array.from({ length: 8 }, (_, index) => {
  const active = index % 4 === 0;
  const apps = Array.from({ length: active ? 100 : 0 }, (_, window) => `Editor ${window + 1}`);
  return {
    name: `Workspace ${index + 1}`,
    displayId: displays[Math.floor(index / 4)].id,
    fallback: false,
    active,
    focused: index === 0,
    members: apps.length,
    parked: 0,
    apps,
    activeLayout: "zones",
    zoneWindows: apps.map((app, window) => ({ app, zone: window % 2 === 0 ? "halves-1" : "halves-2" })),
  };
});

const rows: NamedWorkspace[] = workspaces.map(({ name, displayId }) => ({
  name,
  display: displayId ?? "",
  layout: "zones",
  color: null,
  enter: [],
  leave: [],
  keys: [],
  benches: [],
  commands: [],
}));

const status: ManagementStatus = {
  displays,
  workspaces,
  ownership: "manager",
  enabled: true,
};

const barState: BarState = {
  revision: 1,
  display: { id: "main", layout: "capsules", notchWidth: 160, notchHeight: 32, notchOffset: 0, narrow: false, widgets: [] },
  workspaces: {
    managing: true,
    rows: workspaces.map(({ name, displayId, focused, active, members }) => ({
      name, displayId, focused, showing: active, windows: members,
    })),
  },
  frontApp: { pid: 42, name: "Editor", bundleId: null, icon: null },
  panel: null,
};

const systemReading: SystemReading = {
  revision: 1,
  cpuPercent: 18,
  cpuHistory: [15, 18],
  detail: null,
  memory: { usedBytes: 8 * 1024 ** 3, totalBytes: 16 * 1024 ** 3, usedPercent: 50 },
};

const deviceReading: DeviceReading = {
  revision: 1,
  clock: { time: "10:42", minuteMs: Date.UTC(2026, 11, 3, 10, 42), offsetSeconds: 0, firstWeekday: 1 },
  battery: { percent: 82, power: { kind: "discharging", minutes: 370 } },
  audio: { outputId: 1, name: "Speakers", volume: 45, volumeSettable: true, muted: false, muteSettable: true },
  displayAwake: null,
};

test("Desktop map render", async ({ bench }) => {
  const mount = () => {
    render(<DesktopMap status={status} rows={rows} tiling={null} platform="macos"
      selection={{ kind: "desktop" }} barOn paused={false} onSelect={() => {}} />);
  };
  mount();
  expect(screen.getAllByText("Editor 1 +49")).toHaveLength(2);
  expect(screen.getAllByText("Editor 2 +49")).toHaveLength(2);
  cleanup();

  await bench("desktop-map/200", { afterEach: cleanup }, mount).run();
});

test("Workspace bar render", async ({ bench }) => {
  mockWindows("bar-main");
  const mockState = () => {
    mockCommands({
      bar_state: () => barState,
      system_reading: () => systemReading,
      device_reading: () => deviceReading,
    });
  };
  const mount = async () => { await act(async () => { render(<BarWindow />); }); };
  const unmount = async () => { await act(async () => { cleanup(); }); };
  mockState();
  await mount();
  expect(screen.getAllByRole("button", { description: /100 windows$/ })).toHaveLength(2);
  expect(screen.getByRole("group", { name: "Front app" })).toHaveTextContent("Editor");
  for (const name of ["CPU: 18%", "Memory: 50%", /^Battery: 82%/, "Volume: 45%", /^Clock: 10:42/]) {
    expect(screen.getByRole("button", { name })).toBeInTheDocument();
  }
  await unmount();

  await bench("bar/200", { beforeEach: mockState, afterEach: unmount }, mount).run();
});
