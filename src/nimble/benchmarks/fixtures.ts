import type { BarSettingsStatus, BarState } from "../src/bar/api";
import type { DeviceReading } from "../src/bar/device/api";
import type { SystemReading } from "../src/bar/system/api";
import type { ManagementStatus, NamedWorkspace, WorkspaceState } from "../src/live-workspaces/api";
import { barStatus, HISENSE, MACBOOK, ownerSetup } from "../src/test/mockBarSettings";

/** Two displays and eight Workspaces holding 200 windows between them. */
export const displays: ManagementStatus["displays"] = [
  { id: "main", name: "Built-in", builtIn: true, primary: true, workArea: { x: 0, y: 0, width: 1512, height: 945 } },
  { id: "external", name: "External", primary: false, workArea: { x: 1512, y: 0, width: 1920, height: 1080 } },
];

export const workspaces: WorkspaceState[] = Array.from({ length: 8 }, (_, index) => {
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

export const rows: NamedWorkspace[] = workspaces.map(({ name, displayId }) => ({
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

export const barSettings: BarSettingsStatus = barStatus({
  ...ownerSetup(),
  displays: [
    { ...MACBOOK, id: "main", size: [1512, 945] },
    { ...HISENSE, id: "external", size: [1920, 1080], origin: [1512, 0], position: "right" },
  ],
});

export const status: ManagementStatus = {
  displays,
  workspaces,
  ownership: "manager",
  enabled: true,
};

/** The bar's state with `focused` as the focused and showing Workspace on the main display. */
export function barState(revision = 1, focused = 0): BarState {
  return {
    revision,
    display: { id: "main", layout: "capsules", notchWidth: 160, notchHeight: 32, notchOffset: 0, narrow: false, widgets: [],
      shape: { side: "top", length: "floating", thickness: 32, margin: 4, radius: 9, align: "centre", finish: "plain",
        start: ["frontApp"], centre: [], end: ["workspaces", "cpu", "memory", "battery", "volume", "clock"] },
    },
    workspaces: {
      managing: true,
      rows: workspaces.map(({ name, displayId, members }, index) => {
        const here = displayId === "main";
        return {
          name,
          displayId,
          focused: index === focused,
          showing: here ? index === focused : index === 4,
          windows: here ? (index === focused ? 100 : 0) : members,
        };
      }),
    },
    frontApp: { pid: 42, name: "Editor", bundleId: null, icon: null },
    panel: null,
  };
}

export const systemReading: SystemReading = {
  revision: 1,
  cpuPercent: 18,
  cpuHistory: [15, 18],
  detail: null,
  memory: { usedBytes: 8 * 1024 ** 3, totalBytes: 16 * 1024 ** 3, usedPercent: 50 },
};

export const deviceReading: DeviceReading = {
  revision: 1,
  clock: { time: "10:42", minuteMs: Date.UTC(2026, 11, 3, 10, 42), offsetSeconds: 0, firstWeekday: 1 },
  battery: { percent: 82, power: { kind: "discharging", minutes: 370 } },
  audio: { outputId: 1, name: "Speakers", volume: 45, volumeSettable: true, muted: false, muteSettable: true },
  displayAwake: null,
};
