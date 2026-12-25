import { memo, type CSSProperties, type ReactNode } from "react";
import { Glyph } from "../../workspace/Plate";
import type { BenchItemKind, BenchProgress } from "../api";
import type { StoredPreset } from "../preset";
import { THEMES, themeOf, themeTokensWith } from "../themes/themes";
import { benchCopy, benchTone, hasProblem, isTerminal, plateColour, plateGlyph, progressPercent, type BenchTone } from "./benchProgress";
import type { BenchNotchState } from "./useBenchNotch";
import "../themes/themed.css";
import "./bench.css";

interface Props {
  notch: BenchNotchState;
  preset: StoredPreset | undefined;
  side: "top" | "bottom";
  /** From the window's edge to the far side of the bar. */
  top: number;
  /** The camera housing the run hangs from, when the bar wraps one. */
  camera: { width: number; height: number; offset: number } | null;
  onOpenDetails: () => void;
}

const ICONS: Record<BenchItemKind | "switch" | "ok" | "warn" | "bad", string> = {
  app: "M3 5Q3 3 5 3H19Q21 3 21 5V19Q21 21 19 21H5Q3 21 3 19Z M7 7h.2M11 7h.2",
  folder: "M2 6Q2 4 4 4H10L13 7H20Q22 7 22 9V18Q22 20 20 20H4Q2 20 2 18Z M3 10H21",
  url: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M3 12H21M12 3Q4 12 12 21Q20 12 12 3",
  command: "M4 5L11 12L4 19M13 19H21",
  other: "M3 5Q3 3 5 3H19Q21 3 21 5V19Q21 21 19 21H5Q3 21 3 19Z",
  switch: "M3 8H20L16 4M21 16H4L8 20",
  ok: "M4 12L10 18L20 6",
  warn: "M12 3L22 20H2ZM12 9V13M12 16V16.2",
  bad: "M5 5L19 19M19 5L5 19",
};

function StepIcon({ bench, tone }: { bench: BenchProgress; tone: BenchTone }): ReactNode {
  if (!isTerminal(bench) && bench.currentKind === "app" && bench.currentIcon) return <img src={bench.currentIcon} alt="" />;
  const kind = isTerminal(bench) ? (tone === "running" ? "ok" : tone)
    : bench.currentKind ?? (bench.mode === "switch" ? "switch" : "app");
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.85" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={ICONS[kind]} />
    </svg>
  );
}

function BenchPlate({ bench }: { bench: Pick<BenchProgress, "profileId" | "color" | "glyph"> }) {
  return <span className={`bench-plate c${plateColour(bench)}`} aria-hidden="true"><Glyph shape={plateGlyph(bench)} /></span>;
}

/** Past this many steps the cells are too narrow to tell apart, so the meter fills as one. */
const MOST_CELLS = 24;

function Meter({ settled, total }: { settled: number; total: number }) {
  const cells = Math.max(1, Math.min(total, MOST_CELLS));
  const lit = total <= MOST_CELLS ? settled : Math.round((settled / total) * cells);
  return <div className="bench-meter" aria-hidden="true">{Array.from({ length: cells }, (_, at) => <i key={at} className={at < lit ? "lit" : undefined} />)}</div>;
}

function Card({ bench, notch, onOpenDetails }: { bench: BenchProgress; notch: BenchNotchState; onOpenDetails: () => void }) {
  const { open, nodeRef, onPointerEnter, onPointerLeave, onFocus, onBlur } = notch;
  const copy = benchCopy(bench);
  const tone = benchTone(bench);
  const done = isTerminal(bench);
  const percent = progressPercent(bench.settled, bench.total);
  const spoken = `${bench.settled} of ${bench.total}`;
  const item = bench.detailItem && copy.subtitle.startsWith(`${bench.detailItem}: `) ? bench.detailItem : null;
  return (
    <div
      ref={nodeRef}
      className="bench-card"
      data-phase={open ? "open" : "folding"}
      data-tone={tone}
      inert={!open || undefined}
      role="status"
      aria-live="polite"
      aria-label={`${bench.profileName}: ${copy.title}, ${spoken}`}
      onPointerEnter={onPointerEnter}
      onPointerLeave={onPointerLeave}
      onFocus={onFocus}
      onBlur={onBlur}
    >
      <div className="bench-inside">
        <div className="bench-ears">
          <b className="bench-name"><BenchPlate bench={bench} /><span title={bench.profileName}>{bench.profileName}</span></b>
          <span className="bench-mode">{bench.mode === "switch" && <span aria-hidden="true">→ </span>}{copy.modeLabel}</span>
          <b className="bench-ratio"><span aria-hidden="true">{copy.ratio}</span><span className="visually-hidden">{spoken}</span></b>
        </div>
        <div className="bench-progress">
          <div className="bench-body">
            <div key={`${bench.id}:${bench.state}:${bench.settled}:${bench.currentLabel ?? ""}`} className="bench-step">
              <span className="bench-symbol"><StepIcon bench={bench} tone={tone} /></span>
              <div className="bench-copy">
                <b title={copy.title}>{copy.title}</b>
                <small title={copy.subtitle}>
                  {item && <span className="bench-item">{item}:</span>}
                  {item && " "}
                  <span className="bench-reason">{item ? copy.subtitle.slice(item.length + 2) : copy.subtitle}</span>
                </small>
              </div>
              {done && hasProblem(bench)
                ? <button type="button" className="bench-details" onClick={onOpenDetails}>Details <i aria-hidden="true">›</i></button>
                : bench.state !== "cancelled" && <strong style={{ "--pct": `${percent}%` } as CSSProperties} aria-hidden="true">{done ? "✓" : `${percent}%`}</strong>}
            </div>
            <Meter settled={bench.settled} total={bench.total} />
          </div>
        </div>
      </div>
    </div>
  );
}

/**
 * A Bench run at the notch, or under the bar without one: the Bench's plate
 * drops in, its tab widens, and the card unfolds from that seam. A clean run
 * too short for a card lights the notch's edge instead.
 */
export const NotchBenchProgress = memo(function NotchBenchProgress({ notch, preset, side, top, camera, onOpenDetails }: Props) {
  const { shown, caught, fastFlash } = notch;
  if (!shown && !caught && !fastFlash) return null;
  const theme = themeOf(preset?.skin) ?? THEMES.monolith;
  const style = {
    ...themeTokensWith(theme.id, { dark: preset?.dark, light: preset?.light, panelBlur: preset?.panelBlur }),
    "--bench-top": `${camera?.height ?? top}px`,
    "--bench-shift": `${camera?.offset ?? 0}px`,
    "--bench-notch": `${camera?.width ?? 78}px`,
  } as CSSProperties;
  return (
    <div className={`bench-run themed sk-${theme.id}`} style={style} data-side={side} data-joined={camera ? "" : undefined}>
      {fastFlash > 0 && <span key={fastFlash} className="bench-flash" />}
      {caught && (
        <span key={caught.key} className="bench-tab" data-phase={shown ? "leaving" : "caught"} style={{ "--since": `${caught.since}ms` } as CSSProperties} aria-hidden="true">
          <BenchPlate bench={caught.bench} />
        </span>
      )}
      {shown && <div className="bench-landing"><Card bench={shown} notch={notch} onOpenDetails={onOpenDetails} /></div>}
    </div>
  );
});
