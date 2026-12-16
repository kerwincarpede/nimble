import type { ReactNode } from "react";
import type { DeviceAudio, DeviceBattery } from "../device/api";
import type { SystemPressure } from "../system/api";
import { batteryLook, cpuLook, memoryLook, RING_LENGTH, RING_RADIUS, volumeLook, type GlyphLook, type RingLook } from "./glyphState";
import "./glyphs.css";

export function Glyph({ look, kind, children }: { look: GlyphLook; kind: string; children: ReactNode }) {
  return (
    <svg key={look.key} className={`bar-state-icon bar-glyph-${kind}`} viewBox="0 0 24 24" aria-hidden="true" data-tone={look.tone}>
      {children}
      {look.badge && <circle className="bar-glyph-badge" cx="19.6" cy="4.4" r="3.4" />}
    </svg>
  );
}

const PLUG = "M9.4 7.6v2.6M13 7.6v2.6M7.9 10.4h6.6v1.7a3.3 3.3 0 0 1-6.6 0zM11.2 15.4v2.2";

export function BatteryGlyph({ battery }: { battery: DeviceBattery }) {
  const look = batteryLook(battery);
  return (
    <Glyph look={look} kind="battery">
      <rect className="bar-glyph-line" x="2.5" y="7" width="16.6" height="10" rx="2.8" />
      <rect x="19.9" y="10" width="2.2" height="4" rx="0.8" fill="currentColor" />
      {[0, 1, 2, 3].map((cell) => (
        <rect key={cell} className="bar-glyph-cell" data-on={cell < look.cells || undefined} data-dim={look.power === "charging" || undefined}
          x={4.5 + cell * 3.4} y="9.2" width="2.4" height="5.6" rx="0.7" />
      ))}
      {look.power === "charging" && <path className="bar-glyph-bolt" d="M12.2 4.4 7.6 12.6h3.5l-1.1 7 4.8-8.6h-3.6z" />}
      {look.power === "plugged" && <g className="bar-glyph-plug">
        <path className="bar-glyph-plug-under" d={PLUG} />
        <path className="bar-glyph-plug-over" d={PLUG} />
      </g>}
    </Glyph>
  );
}

const SPEAKER = "M3.8 9.4h3.1l4.6-4v13.2l-4.6-4H3.8z";
const WAVES = ["M14.6 9.8a3.1 3.1 0 0 1 0 4.4", "M17 7.6a6.3 6.3 0 0 1 0 8.8", "M19.4 5.4a9.5 9.5 0 0 1 0 13.2"];

export function VolumeGlyph({ audio }: { audio: DeviceAudio | null }) {
  const look = volumeLook(audio);
  return (
    <Glyph look={look} kind="volume">
      {look.kind === "none"
        ? <path className="bar-glyph-thin bar-glyph-dashed" d={SPEAKER} />
        : <path className="bar-glyph-speaker" d={SPEAKER} />}
      {WAVES.slice(0, look.waves).map((wave) => <path key={wave} className="bar-glyph-line bar-glyph-wave" d={wave} />)}
      {look.kind === "muted" && <path className="bar-glyph-line" d="M15.6 9.2l5.6 5.6m0-5.6-5.6 5.6" />}
      {look.kind === "unknown" && <path className="bar-glyph-line" d="M15.8 12h5.4" />}
    </Glyph>
  );
}

const PINS = "M9.5 2.6v2.6M14.5 2.6v2.6M9.5 18.8v2.6M14.5 18.8v2.6M2.6 9.5h2.6M2.6 14.5h2.6M18.8 9.5h2.6M18.8 14.5h2.6";
const CORE: [number, number][] = [[15.2, 0], [12, 3.2], [8.8, 6.4], [8.8, 6.4]];

export function CpuGlyph({ percent }: { percent: number | null }) {
  const look = cpuLook(percent);
  const [y, height] = CORE[look.band ?? 0];
  return (
    <Glyph look={look} kind="cpu">
      <rect className={`bar-glyph-line${look.band === null ? " bar-glyph-dashed" : ""}`} x="5.5" y="5.5" width="13" height="13" rx="2.8" />
      <path className="bar-glyph-line" d={PINS} />
      <rect className="bar-glyph-thin" x="8.8" y="8.8" width="6.4" height="6.4" rx="1.2" />
      {height > 0 && <rect className="bar-glyph-core" x="8.8" y={y} width="6.4" height={height} />}
    </Glyph>
  );
}

export function MemoryGlyph({ percent, pressure }: { percent: number | null; pressure: SystemPressure | null }) {
  const look = memoryLook(percent, pressure);
  return (
    <Glyph look={look} kind="memory">
      <rect className={`bar-glyph-line${look.lit === null ? " bar-glyph-dashed" : ""}`} x="2.8" y="6.4" width="18.4" height="9.2" rx="1.8" />
      <path className="bar-glyph-line" d="M6 15.6v2.6M9.4 15.6v2.6M12.8 15.6v2.6M16.2 15.6v2.6" />
      {[0, 1, 2].map((die) => (
        <rect key={die} className="bar-glyph-die" data-on={look.lit !== null && die < look.lit ? true : undefined}
          x={5.4 + die * 4.8} y="8.9" width="3.6" height="3.8" rx="0.6" />
      ))}
    </Glyph>
  );
}

export function CupGlyph() {
  return (
    <Glyph look={{ key: "cup", badge: false }} kind="cup">
      <path className="bar-glyph-line" d="M5 10h11v4.6a4.4 4.4 0 0 1-4.4 4.4h-2.2A4.4 4.4 0 0 1 5 14.6z" />
      <path className="bar-glyph-line" d="M16 11.4h1.4a2.3 2.3 0 0 1 0 4.6H16" />
      <path className="bar-glyph-line bar-glyph-steam" d="M8.6 3.4c-.9 1.1.9 1.9 0 3.2" />
      <path className="bar-glyph-line bar-glyph-steam" d="M12.4 3.4c-.9 1.1.9 1.9 0 3.2" />
    </Glyph>
  );
}

const MARKS: Record<string, ReactNode> = {
  claude: <path d="M12 7.2v9.6M7.2 12h9.6M8.6 8.6l6.8 6.8M15.4 8.6l-6.8 6.8" />,
  codex: <path d="M12 7.3l4.1 2.35v4.7L12 16.7l-4.1-2.35v-4.7z" />,
  copilot: <><circle cx="9.3" cy="12.6" r="1.9" /><circle cx="14.7" cy="12.6" r="1.9" /><path d="M7.4 9.4c1.4-1.5 7.8-1.5 9.2 0" /></>,
  antigravity: <path d="M12 7.4l4.4 8.2H7.6z" />,
  waiting: <path d="M10 9v6M14 9v6" />,
  checking: <><path d="M16.2 10a4.6 4.6 0 1 0 .3 3.4" /><path d="M16.6 6.8v3.4h-3.4" /></>,
  error: <><path d="M12 8v4.6" /><circle className="bar-glyph-solid" cx="12" cy="15.6" r="1.1" /></>,
};

function mark(state: RingLook["state"], provider: string, name: string) {
  return MARKS[state] ?? MARKS[provider] ?? (
    <text className="bar-glyph-letter" x="12" y="15.4" textAnchor="middle">{name.trim().charAt(0).toUpperCase() || "?"}</text>
  );
}

export function RingGlyph({ look, provider, name }: { look: RingLook; provider: string; name: string }) {
  return (
    <Glyph look={look} kind="ring">
      <circle className="bar-glyph-track" data-dashed={look.dashed || undefined} cx="12" cy="12" r={RING_RADIUS} />
      {look.arc > 0 && <circle className="bar-glyph-arc" data-faded={look.faded || undefined} cx="12" cy="12" r={RING_RADIUS}
        strokeDasharray={`${look.arc.toFixed(2)} ${RING_LENGTH.toFixed(2)}`} transform="rotate(-90 12 12)" />}
      {look.pip && <circle className="bar-glyph-pip" cx={look.pip.x.toFixed(2)} cy={look.pip.y.toFixed(2)} r="1.4" />}
      <g className="bar-glyph-mark" data-dim={look.dim || undefined}>{mark(look.state, provider, name)}</g>
    </Glyph>
  );
}
