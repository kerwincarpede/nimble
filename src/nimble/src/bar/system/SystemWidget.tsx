import { createContext, memo, useContext, type MouseEventHandler, type ReactNode } from "react";
import { CpuGlyph, MemoryGlyph } from "../glyphs/Glyphs";
import { ReadingRing } from "../glyphs/ReadingRing";
import { cpuLook, memoryLook } from "../glyphs/glyphState";
import { SYSTEM_SOURCE, SystemPanelReading } from "../readings";
import { useBarReading } from "../useBarReading";
import type { SystemPressure, SystemReading } from "./api";
import { SegmentMeter } from "./SegmentMeter";
import "./system.css";

const CpuPercent = createContext<number | null>(null);
const MemoryPercent = createContext<number | null>(null);
const MemoryPressure = createContext<SystemPressure | null>(null);

const digits = "0123456789 ";
const glyphRows = (glyphs: string) => Array.from(glyphs, (glyph) => <span key={glyph}>{glyph}</span>);
const digitRows = glyphRows(digits);
const suffixRows = glyphRows("%—");

function GlyphStrip({ rows, row, blank }: { rows: ReactNode; row: number; blank?: boolean }) {
  return (
    <span className="bar-system-glyph-clip" data-blank={blank || undefined}>
      <span className="bar-system-glyph-strip" style={{ transform: `translate3d(0, ${-row}em, 0)` }}>
        {rows}
      </span>
    </span>
  );
}

function PercentGlyphs({ percent }: { percent: number | null }) {
  const paddedDigits = (percent === null ? "" : String(percent)).padStart(3, " ");
  return (
    <span className="bar-system-value" aria-hidden="true">
      {Array.from(paddedDigits, (digit, place) => <GlyphStrip key={place} rows={digitRows} row={digits.indexOf(digit)} blank={digit === " "} />)}
      <GlyphStrip rows={suffixRows} row={percent === null ? 1 : 0} />
    </span>
  );
}

function StaticPercent({ percent }: { percent: number | null }) {
  const paddedDigits = (percent === null ? "" : String(percent)).padStart(3, " ");
  return (
    <span className="bar-system-value" aria-hidden="true">
      {Array.from(paddedDigits, (digit, place) => (
        <span key={place} className="bar-system-glyph-clip" data-blank={digit === " " || undefined}>{digit}</span>
      ))}
      <span className="bar-system-glyph-clip">{percent === null ? "—" : "%"}</span>
    </span>
  );
}

function ProvidedSystemReadings({ reading, children }: { reading: SystemReading | null; children: ReactNode }) {
  return (
    <CpuPercent value={reading?.cpuPercent ?? null}>
      <MemoryPercent value={reading?.memory?.usedPercent ?? null}>
        <MemoryPressure value={reading?.detail?.pressure ?? null}>
          <SystemPanelReading value={reading}>{children}</SystemPanelReading>
        </MemoryPressure>
      </MemoryPercent>
    </CpuPercent>
  );
}

function LiveSystemReadings({ enabled, children }: { enabled: boolean; children: ReactNode }) {
  return <ProvidedSystemReadings reading={useBarReading(SYSTEM_SOURCE, enabled)}>{children}</ProvidedSystemReadings>;
}

export function SystemReadings({ enabled = true, value, children }: { enabled?: boolean; value?: SystemReading; children: ReactNode }) {
  if (value !== undefined) return <ProvidedSystemReadings reading={value}>{children}</ProvidedSystemReadings>;
  return <LiveSystemReadings enabled={enabled}>{children}</LiveSystemReadings>;
}

function loadLevel(percent: number | null): SystemPressure | null {
  return percent === null ? null : percent >= 90 ? "critical" : percent >= 70 ? "warning" : "normal";
}

function levelOf(kind: "cpu" | "memory", percent: number | null, pressure: SystemPressure | null) {
  const { tone } = kind === "cpu" ? cpuLook(percent) : memoryLook(percent, pressure);
  return tone === "warn" || tone === "bad" ? tone : undefined;
}

function glyphWords(kind: "cpu" | "memory", percent: number | null, pressure: SystemPressure | null) {
  const word = kind === "cpu" ? cpuLook(percent).word : memoryLook(percent, pressure).word;
  return percent === null || !word ? "" : `, ${word}`;
}

export const CPU_ICON = (
  <svg className="i bar-cpu-chip" viewBox="0 0 16 16" aria-hidden="true">
    <rect x="3.5" y="3.5" width="9" height="9" rx="1.5" />
    <rect x="6" y="6" width="4" height="4" rx="0.5" />
    <path d="M6 1.5v2m4-2v2M6 12.5v2m4-2v2M1.5 6h2m-2 4h2M12.5 6h2m-2 4h2" />
  </svg>
);

export const MEMORY_ICON = (
  <svg className="i bar-memory-stick" viewBox="0 0 16 16" aria-hidden="true">
    <rect x="1.5" y="4" width="13" height="6.5" rx="1" />
    <path d="M4 6.5v1.5m2.67-1.5v1.5m2.66-1.5v1.5M12 6.5v1.5M3 10.5V12m2.5-1.5V12m5-1.5V12m2.5-1.5V12" />
  </svg>
);

export const SystemWidget = memo(function SystemWidget({ kind, iconOnly, glyph = false, segments = false, ring = false, still = false, expanded, onClick }: {
  kind: "cpu" | "memory";
  iconOnly: boolean;
  glyph?: boolean;
  segments?: boolean;
  ring?: boolean;
  still?: boolean;
  expanded: boolean;
  onClick: MouseEventHandler<HTMLButtonElement>;
}) {
  const percent = useContext(kind === "cpu" ? CpuPercent : MemoryPercent);
  const pressure = useContext(MemoryPressure);
  const label = kind === "cpu" ? "CPU" : "Memory";
  const reading = percent === null ? `${label} unavailable` : `${label}: ${percent}%`;
  const state = glyph && !segments;
  const picture = kind === "cpu"
    ? state ? <CpuGlyph percent={percent} /> : CPU_ICON
    : state ? <MemoryGlyph percent={percent} pressure={pressure} /> : MEMORY_ICON;
  const description = glyph ? reading + glyphWords(kind, percent, pressure) : reading;
  return (
    <button type="button" className={`bar-slot bar-system-reading bar-system-${kind}`} aria-label={description}
      title={glyph ? description : undefined} data-level={levelOf(kind, percent, pressure)} data-glyph={glyph || undefined}
      aria-haspopup="dialog" aria-expanded={expanded} data-panel-trigger onClick={onClick}>
      {ring ? <ReadingRing percent={percent}>{picture}</ReadingRing> : picture}
      {segments && <SegmentMeter percent={percent} level={kind === "cpu" ? loadLevel(percent) : pressure} />}
      {!iconOnly && !glyph && (still ? <StaticPercent percent={percent} /> : <PercentGlyphs percent={percent} />)}
    </button>
  );
});
