import type { WorkspaceMode } from "../../leader/types";
import type { BenchItemKind, BenchProgress } from "../api";
import type { GlyphShape } from "../../workspace/api";

export const FAST_RUN_MS = 300;
export const SUCCESS_DWELL_MS = 1550;
export const ERROR_DWELL_MS = 4200;
export const REDUCED_SUCCESS_DWELL_MS = 1000;
export const REDUCED_ERROR_DWELL_MS = 3200;
/** The text leaves first, then the card folds back for 260 ms. */
export const FOLD_OUT_MS = 308;
const HARD_FOLD_OUT_MS = 220;
const REDUCED_FOLD_OUT_MS = 90;
/** How long the Bench's tab stays behind the card that unfolds from it. */
export const TAB_LEAVES_MS = 148;
export const FAST_FLASH_MS = 560;
export const HOVER_LEAVE_CLOSE_MS = 360;

export function foldOutMs(skin: string, reduced: boolean): number {
  return reduced ? REDUCED_FOLD_OUT_MS : skin === "overdrive" ? HARD_FOLD_OUT_MS : FOLD_OUT_MS;
}

export type BenchTone = "running" | "switch" | "ok" | "warn" | "bad";

export interface BenchCopy {
  modeLabel: string;
  ratio: string;
  title: string;
  subtitle: string;
  dotKind: BenchItemKind | "ok" | "warn" | "bad";
}

const GLYPHS: GlyphShape[] = ["ring", "square", "tri", "diamond", "bars", "cross"];

function hash(text: string): number {
  let value = 0;
  for (let i = 0; i < text.length; i += 1) {
    value = (value * 31 + text.charCodeAt(i)) >>> 0;
  }
  return value;
}

export function plateColour(bench: Pick<BenchProgress, "profileId" | "color">): number {
  if (typeof bench.color === "number" && bench.color >= 1 && bench.color <= 6) {
    return bench.color;
  }
  return (hash(bench.profileId) % 6) + 1;
}

export function plateGlyph(bench: Pick<BenchProgress, "profileId" | "glyph">): GlyphShape {
  if (bench.glyph && (GLYPHS as string[]).includes(bench.glyph)) {
    return bench.glyph as GlyphShape;
  }
  return GLYPHS[hash(`${bench.profileId}:g`) % GLYPHS.length];
}

export function hasProblem(bench: BenchProgress): boolean {
  return bench.failed > 0 || bench.unplaced > 0 || bench.unavailable > 0 || bench.layoutIssue;
}

export function isTerminal(bench: BenchProgress): boolean {
  return bench.state === "finished" || bench.state === "cancelled";
}

export function isFastCleanRun(bench: BenchProgress, wasExpanded: boolean): boolean {
  return !wasExpanded
    && bench.state === "finished"
    && !hasProblem(bench)
    && !bench.detail
    && bench.durationMs < FAST_RUN_MS;
}

export function progressPercent(settled: number, total: number): number {
  if (total <= 0) return settled > 0 ? 100 : 0;
  return Math.round(Math.min(100, Math.max(0, (settled / total) * 100)));
}

export function benchTone(bench: BenchProgress): BenchTone {
  if (bench.state === "running" || bench.state === "cancelling") {
    return bench.mode === "switch" ? "switch" : "running";
  }
  if (bench.state === "cancelled") return "warn";
  if (bench.failed > 0) return "bad";
  if (bench.unavailable > 0 || bench.unplaced > 0 || bench.layoutIssue) return "warn";
  return "ok";
}

export function dwellMs(bench: BenchProgress, reduced: boolean): number {
  if (hasProblem(bench)) {
    return reduced ? REDUCED_ERROR_DWELL_MS : ERROR_DWELL_MS;
  }
  return reduced ? REDUCED_SUCCESS_DWELL_MS : SUCCESS_DWELL_MS;
}

function activeVerb(kind: BenchItemKind | null | undefined, mode: WorkspaceMode): string {
  if (mode === "restore") return "Placing window…";
  switch (kind) {
    case "app":
      return "Opening app…";
    case "command":
      return "Running command…";
    case "url":
      return "Opening URL…";
    case "folder":
      return "Opening folder…";
    default:
      return "Working…";
  }
}

export function benchCopy(bench: BenchProgress): BenchCopy {
  const modeLabel = bench.mode === "switch" ? "Switch" : bench.mode === "restore" ? "Rearrange" : "Launch";
  const ratio = `${bench.settled} / ${bench.total}`;
  const kind = bench.currentKind ?? "app";

  if (bench.state === "running") {
    return {
      modeLabel,
      ratio,
      title: bench.currentLabel ?? bench.profileName,
      subtitle: activeVerb(kind, bench.mode),
      dotKind: kind,
    };
  }

  if (bench.state === "cancelling") {
    return {
      modeLabel,
      ratio,
      title: bench.currentLabel ?? bench.profileName,
      subtitle: "Finishing current step…",
      dotKind: "warn",
    };
  }

  if (bench.state === "cancelled") {
    return {
      modeLabel,
      ratio,
      title: "Cancelled",
      subtitle: `${bench.settled} of ${bench.total} settled`,
      dotKind: "warn",
    };
  }

  if (bench.failed > 0) {
    return {
      modeLabel,
      ratio,
      title: `${bench.failed} problem${bench.failed === 1 ? "" : "s"}`,
      subtitle: bench.detail ?? `${bench.settled} of ${bench.total} settled`,
      dotKind: "bad",
    };
  }

  if (bench.unavailable > 0) {
    return {
      modeLabel,
      ratio,
      title: `${bench.unavailable} unavailable`,
      subtitle: bench.detail ?? `${bench.settled} of ${bench.total} settled`,
      dotKind: "warn",
    };
  }

  if (bench.unplaced > 0) {
    return {
      modeLabel,
      ratio,
      title: `${bench.unplaced} window${bench.unplaced === 1 ? "" : "s"} unplaced`,
      subtitle: bench.detail ?? `${bench.settled} of ${bench.total} settled`,
      dotKind: "warn",
    };
  }

  if (bench.layoutIssue) {
    return {
      modeLabel,
      ratio,
      title: "Layout incomplete",
      subtitle: bench.detail ?? `${bench.settled} of ${bench.total} settled`,
      dotKind: "warn",
    };
  }

  const desk = bench.landingDesk ? ` · Workspace ${bench.landingDesk}` : "";
  const title = bench.mode === "switch"
    ? `Switched to ${bench.profileName}`
    : bench.mode === "restore"
      ? `${bench.profileName} arranged`
      : `${bench.profileName} is ready`;

  return {
    modeLabel,
    ratio,
    title,
    subtitle: bench.detail ?? `${bench.settled} of ${bench.total} settled${desk}`,
    dotKind: "ok",
  };
}
