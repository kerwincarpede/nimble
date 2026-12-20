import type { IconName } from "../app/icons";
import type { AiUsage } from "./ai-usage/api";
import type { BarPanelId, BarWidgetSetting, CapsuleId, CapsuleZone } from "./api";
import type { BluetoothReading } from "./bluetooth/api";
import type { DeviceAudio, DeviceBattery, DeviceClock, DeviceReading } from "./device/api";
import type { GithubReading } from "./github/api";
import type { NetworkReading } from "./network/api";
import type { SystemMemoryReading, SystemReading } from "./system/api";
import type { TeamsReading } from "./teams/api";

export type WidgetGroup = "left" | "centre" | "right";

export interface WidgetSlot {
  id: string;
  label: string;
  group: WidgetGroup;
  defaultEnabled: boolean;
}

export interface WidgetDefinition extends WidgetSlot {
  id: CapsuleId;
  icon: IconName;
  words?: string;
  panel?: BarPanelId;
  panelTitle?: string;
  hover?: string;
  /** Has its own set-up, such as AI usage's accounts. */
  configurable?: boolean;
  /** Shows a % number, which its own Percentages switch can hide. */
  percentages?: boolean;
  sample?: unknown;
}

const SAMPLE_CPU = 18;

const SAMPLE_MEMORY: SystemMemoryReading = {
  usedBytes: 20 * 1024 ** 3,
  totalBytes: 32 * 1024 ** 3,
  usedPercent: 62,
};

const SAMPLE_AI: AiUsage = {
  revision: 1,
  summary: {
    percent: 64,
    tone: "ok",
    stale: false,
    ageMinutes: 0,
    provider: "Claude",
    limit: "Weekly",
    balances: [
      {
        id: "claude",
        provider: "claude",
        name: "Claude",
        percent: 64,
        tone: "ok",
        stale: false,
        ageMinutes: 0,
        limit: "Weekly",
      },
    ],
  },
  providers: null,
  refresh: { configured: true, running: false },
  display: "byProvider",
};

const SAMPLE_NETWORK: NetworkReading = {
  revision: 1,
  connection: { kind: "wifi", name: "Home", strength: 4, address: "192.168.1.20", nameAccess: null },
  wifiOn: true,
  speed: null,
};

const SAMPLE_BLUETOOTH: BluetoothReading = {
  revision: 1,
  bluetooth: {
    state: "connected",
    devices: [{ id: "headphones", name: "Headphones", kind: "audio", connected: true, battery: 80, switchable: true }],
  },
};

const SAMPLE_TEAMS: TeamsReading = {
  revision: 1,
  status: { running: true, inCall: false, unread: { any: true, count: 3 } },
};

const SAMPLE_GITHUB: GithubReading = {
  revision: 1,
  status: "ready",
  login: "kerwincarpede",
  checkedAt: null,
  repositories: [],
};

const SAMPLE_BATTERY: DeviceBattery = {
  percent: 82,
  power: { kind: "discharging", minutes: 320 },
};

const SAMPLE_AUDIO: DeviceAudio = {
  outputId: 1,
  name: "Speakers",
  volume: 60,
  volumeSettable: true,
  muted: false,
  muteSettable: true,
};

const SAMPLE_CLOCK: DeviceClock = {
  time: "9:41",
  minuteMs: Date.UTC(2026, 5, 9, 9, 41),
  offsetSeconds: 0,
  firstWeekday: 1,
};

export const WIDGETS: readonly WidgetDefinition[] = [
  { id: "frontApp", label: "Front app", icon: "app", group: "left", defaultEnabled: true },
  {
    id: "workspaces",
    label: "Workspaces",
    icon: "tiles",
    group: "centre",
    defaultEnabled: true,
    panel: "overview",
    panelTitle: "Workspaces overview",
    hover: ".bar-workspace[aria-current], .bar-overflow",
  },
  {
    id: "cpu",
    label: "CPU",
    icon: "cpu",
    group: "right",
    defaultEnabled: true,
    panel: "cpu",
    hover: ".bar-system-cpu",
    percentages: true,
    sample: SAMPLE_CPU,
  },
  {
    id: "memory",
    label: "Memory",
    icon: "memory",
    group: "right",
    defaultEnabled: true,
    panel: "memory",
    hover: ".bar-system-memory",
    percentages: true,
    sample: SAMPLE_MEMORY,
  },
  {
    id: "ai",
    label: "AI usage",
    icon: "spark",
    words: "Uses the network",
    group: "left",
    defaultEnabled: false,
    panel: "aiUsage",
    hover: ".bar-ai-reading",
    configurable: true,
    percentages: true,
    sample: SAMPLE_AI,
  },
  {
    id: "network",
    label: "Network",
    icon: "wifi",
    group: "right",
    defaultEnabled: false,
    panel: "network",
    hover: ".bar-network",
    sample: SAMPLE_NETWORK,
  },
  {
    id: "bluetooth",
    label: "Bluetooth",
    icon: "bluetooth",
    group: "right",
    defaultEnabled: false,
    panel: "bluetooth",
    hover: ".bar-bluetooth",
    sample: SAMPLE_BLUETOOTH,
  },
  {
    id: "teams",
    label: "Teams",
    icon: "people",
    group: "right",
    defaultEnabled: false,
    panel: "teams",
    hover: ".bar-teams",
    sample: SAMPLE_TEAMS,
  },
  {
    id: "github",
    label: "GitHub",
    icon: "github",
    words: "Uses the network",
    group: "right",
    defaultEnabled: false,
    panel: "github",
    hover: ".bar-github",
    configurable: true,
    sample: SAMPLE_GITHUB,
  },
  {
    id: "battery",
    label: "Battery",
    icon: "battery",
    group: "right",
    defaultEnabled: true,
    panel: "battery",
    hover: ".bar-device-battery",
    percentages: true,
    sample: SAMPLE_BATTERY,
  },
  {
    id: "volume",
    label: "Volume",
    icon: "volume",
    group: "right",
    defaultEnabled: true,
    panel: "volume",
    panelTitle: "Sound",
    hover: ".bar-device-volume",
    percentages: true,
    sample: SAMPLE_AUDIO,
  },
  {
    id: "clock",
    label: "Clock",
    icon: "history",
    group: "right",
    defaultEnabled: true,
    panel: "clock",
    hover: ".bar-device-clock",
    sample: SAMPLE_CLOCK,
  },
];

const BY_ID = Object.fromEntries(WIDGETS.map((widget) => [widget.id, widget])) as Record<CapsuleId, WidgetDefinition>;

const BY_PANEL = new Map<BarPanelId, WidgetDefinition>(
  WIDGETS.flatMap((widget) => (widget.panel ? [[widget.panel, widget]] : [])),
);

/** The widgets that show a % number, each with its own Percentages switch. */
export const PERCENTAGE_WIDGETS: readonly CapsuleId[] = WIDGETS.filter((widget) => widget.percentages).map((widget) => widget.id);

/** Whether a widget's dialog on the Widgets page has anything to set. */
export function hasDialog(widget: WidgetDefinition): boolean {
  return !!(widget.configurable || widget.percentages);
}

export function widgetById(id: CapsuleId): WidgetDefinition {
  return BY_ID[id];
}

export function widgetByPanel(panel: BarPanelId): WidgetDefinition | undefined {
  return BY_PANEL.get(panel);
}

export function panelTitle(panel: BarPanelId): string {
  const widget = BY_PANEL.get(panel);
  return widget?.panelTitle ?? widget?.label ?? "";
}

export const WIDGET_SAMPLES = {
  device: {
    revision: 1,
    clock: BY_ID.clock.sample as DeviceClock,
    battery: BY_ID.battery.sample as DeviceBattery,
    audio: BY_ID.volume.sample as DeviceAudio,
    displayAwake: null,
  } satisfies DeviceReading,
  system: {
    revision: 1,
    cpuPercent: BY_ID.cpu.sample as number,
    cpuHistory: [],
    memory: BY_ID.memory.sample as SystemMemoryReading,
    detail: null,
  } satisfies SystemReading,
  ai: BY_ID.ai.sample as AiUsage,
  network: BY_ID.network.sample as NetworkReading,
  bluetooth: BY_ID.bluetooth.sample as BluetoothReading,
  teams: BY_ID.teams.sample as TeamsReading,
  github: BY_ID.github.sample as GithubReading,
};

export interface WidgetChoice extends WidgetSlot {
  enabled: boolean;
  zone?: CapsuleZone;
}

export function arrangeWidgets(saved: BarWidgetSetting[], available: readonly WidgetSlot[] = WIDGETS): WidgetChoice[] {
  const known = new Map(available.map((widget) => [widget.id, widget]));
  const rank = new Map(available.map((widget, index) => [widget.id, index]));
  const seen = new Set<string>();
  const choices: WidgetChoice[] = [];
  for (const { id, enabled, zone } of saved) {
    const widget = known.get(id);
    if (!widget || seen.has(id)) continue;
    seen.add(id);
    choices.push(zone ? { ...widget, enabled, zone } : { ...widget, enabled });
  }
  available.forEach((widget, index) => {
    if (seen.has(widget.id)) return;
    const at = choices.findIndex((choice) => seen.has(choice.id) && (rank.get(choice.id) ?? 0) > index);
    const choice = { ...widget, enabled: widget.defaultEnabled };
    if (at < 0) choices.push(choice);
    else choices.splice(at, 0, choice);
  });
  return choices;
}

function placedGroup(widget: WidgetChoice): WidgetGroup {
  if (widget.zone === "start") return "left";
  if (widget.zone === "end") return "right";
  if (widget.zone === "centre" && widget.id === "workspaces") return "centre";
  return widget.group;
}

export function widgetGroups(saved: BarWidgetSetting[], available: readonly WidgetSlot[] = WIDGETS): Record<WidgetGroup, string[]> {
  const groups: Record<WidgetGroup, string[]> = { left: [], centre: [], right: [] };
  for (const widget of arrangeWidgets(saved, available)) {
    if (widget.enabled) groups[placedGroup(widget)].push(widget.id);
  }
  return groups;
}
