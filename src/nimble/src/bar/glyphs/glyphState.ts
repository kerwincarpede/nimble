import type { AccountState } from "../ai-usage/format";
import type { DeviceAudio, DeviceBattery } from "../device/api";
import type { SystemPressure } from "../system/api";

export type GlyphTone = "warn" | "bad" | "muted" | "power";

export interface GlyphLook {
  key: string;
  tone?: GlyphTone;
  badge: boolean;
}

export interface BatteryLook extends GlyphLook {
  cells: number;
  power: "charging" | "plugged" | "battery";
}

const LOW_BATTERY = 20;

export function batteryLook({ percent, power }: DeviceBattery): BatteryLook {
  const cells = percent >= 88 ? 4 : percent >= 63 ? 3 : percent >= 38 ? 2 : percent >= 5 ? 1 : 0;
  const source = power.kind === "charging" ? "charging" : power.kind === "discharging" ? "battery" : "plugged";
  const low = source === "battery" && percent <= LOW_BATTERY;
  return {
    key: `battery:${cells}:${source}:${low}`,
    cells,
    power: source,
    tone: source === "battery" ? (low ? "bad" : undefined) : "power",
    badge: low,
  };
}

export interface VolumeLook extends GlyphLook {
  kind: "none" | "unknown" | "muted" | "level";
  waves: number;
}

export function volumeLook(audio: DeviceAudio | null): VolumeLook {
  if (!audio) return { key: "volume:none", kind: "none", waves: 0, tone: "muted", badge: false };
  if (audio.muted) return { key: "volume:muted", kind: "muted", waves: 0, tone: "muted", badge: false };
  if (audio.volume == null) return { key: "volume:unknown", kind: "unknown", waves: 0, badge: false };
  const waves = audio.volume === 0 ? 0 : audio.volume < 34 ? 1 : audio.volume < 67 ? 2 : 3;
  return { key: `volume:${waves}`, kind: "level", waves, badge: false };
}

export interface CpuLook extends GlyphLook {
  band: number | null;
  word: string;
}

const CPU_WORDS = ["normal load", "normal load", "high load", "very high load"];

export function cpuLook(percent: number | null): CpuLook {
  if (percent === null) return { key: "cpu:none", band: null, word: "no reading", tone: "muted", badge: false };
  const band = percent < 30 ? 0 : percent < 70 ? 1 : percent < 90 ? 2 : 3;
  return {
    key: `cpu:${band}`,
    band,
    word: CPU_WORDS[band],
    tone: band === 3 ? "bad" : band === 2 ? "warn" : undefined,
    badge: band === 3,
  };
}

export interface MemoryLook extends GlyphLook {
  lit: number | null;
  word: string | null;
}

const PRESSURE_WORDS: Record<SystemPressure, string> = {
  normal: "normal pressure",
  warning: "pressure warning",
  critical: "critical pressure",
};

export function memoryLook(percent: number | null, pressure: SystemPressure | null): MemoryLook {
  if (percent === null) return { key: "memory:none", lit: null, word: null, tone: "muted", badge: false };
  const lit = percent < 40 ? 1 : percent < 75 ? 2 : 3;
  return {
    key: `memory:${lit}:${pressure}`,
    lit,
    word: pressure ? PRESSURE_WORDS[pressure] : null,
    tone: pressure === "critical" ? "bad" : pressure === "warning" ? "warn" : undefined,
    badge: pressure === "critical",
  };
}

export type RingState = AccountState | "checking";

export interface RingLook extends GlyphLook {
  state: RingState;
  arc: number;
  pip: { x: number; y: number } | null;
  dashed: boolean;
  faded: boolean;
  dim: boolean;
  stale: boolean;
}

export const RING_RADIUS = 8;
export const RING_LENGTH = 2 * Math.PI * RING_RADIUS;
const PIP_RADIUS = 11;

export function ringLook(percent: number | null, state: AccountState, checking: boolean, pace: number | null): RingLook {
  const shown: RingState = checking && (state === "live" || state === "stale") ? "checking" : state;
  const balance = shown === "signin" || shown === "none" ? null : percent;
  const left = balance ?? 0;
  const quiet = shown === "signin" || shown === "none" || shown === "waiting" || shown === "error";
  const tone: GlyphTone | undefined = quiet ? "muted" : balance === null ? undefined : left < 10 ? "bad" : left < 30 ? "warn" : undefined;
  const angle = pace === null ? null : (pace / 100) * 2 * Math.PI;
  return {
    key: `ring:${shown}:${tone}:${left === 0}`,
    state: shown,
    arc: balance === null || left <= 0 ? 0 : (Math.min(100, left) / 100) * RING_LENGTH,
    pip: balance === null || angle === null ? null : { x: 12 + PIP_RADIUS * Math.sin(angle), y: 12 - PIP_RADIUS * Math.cos(angle) },
    dashed: shown === "stale" || shown === "signin" || shown === "none",
    faded: shown === "waiting" || shown === "error" || shown === "checking",
    dim: shown === "signin" || shown === "none",
    stale: shown === "stale",
    tone,
    badge: shown === "signin" || (balance !== null && left === 0 && shown === "live"),
  };
}
