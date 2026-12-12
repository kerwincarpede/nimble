import type { CSSProperties } from "react";
import { markColor, radius, type HighlightRect, type HighlightSettings, type HighlightState } from "./highlight";
import "./focus.css";

interface Props {
  settings: HighlightSettings;
  rect: HighlightRect;
  deskColor: string | null;
  signal: HighlightState["signal"];
  platform: string;
  solid?: boolean;
  serial?: number;
  moving?: boolean;
  fill?: number;
  within?: { width: number; height: number };
}

function offset(settings: HighlightSettings): number {
  if (settings.placement === "outside") return settings.width;
  if (settings.placement === "center") return settings.width / 2;
  return 0;
}

function framed(rect: HighlightRect, out: number, within: Props["within"]): HighlightRect {
  const right = rect.x + rect.width;
  const bottom = rect.y + rect.height;
  const start = (edge: number) => (within && edge >= 0 ? Math.max(0, edge - out) : edge - out);
  const end = (edge: number, limit: number | undefined) =>
    limit !== undefined && edge <= limit ? Math.min(limit, edge + out) : edge + out;
  const x = start(rect.x);
  const y = start(rect.y);
  return { x, y, width: end(right, within?.width) - x, height: end(bottom, within?.height) - y };
}

export default function Mark({ settings, rect, deskColor, signal, platform, solid = false, serial = 0, moving = false, fill, within }: Props) {
  if (settings.mark === "none") return null;
  const out = offset(settings);
  const r = radius(settings, platform);
  const paused = settings.signals && signal === "paused";
  const frame = framed(rect, out, within);
  const box: CSSProperties = fill === undefined
    ? { left: frame.x, top: frame.y, width: frame.width, height: frame.height }
    : { left: fill - out, top: fill - out, right: fill - out, bottom: fill - out };
  const style = {
    ...box,
    "--hl-color": markColor(settings, deskColor, signal),
    "--hl-w": `${settings.width}px`,
    "--hl-r": `${r + out}px`,
    "--hl-o": solid ? 1 : settings.opacity / 100,
    "--hl-blend": solid ? 0 : settings.blend / 100,
  } as CSSProperties;
  const className = [
    "hl-mark",
    `hl-${settings.mark}`,
    `hl-${settings.motion}`,
    paused ? "hl-paused" : "",
    signal === "leader" && settings.signals ? "hl-leader" : "",
    solid ? "hl-solid" : "",
    moving ? "hl-moving" : "",
  ].filter(Boolean).join(" ");
  return (
    <div key={settings.motion === "flash" ? serial : undefined} className={className} style={style} data-testid="highlight-mark" aria-hidden="true">
      {settings.mark === "corners" && (
        <>
          <span className="hl-c tl" />
          <span className="hl-c tr" />
          <span className="hl-c bl" />
          <span className="hl-c br" />
        </>
      )}
      {settings.mark === "tag" && <span className="hl-tab" />}
    </div>
  );
}

interface DimProps {
  settings: HighlightSettings;
  rect: HighlightRect | null;
  platform: string;
}

export function Dim({ settings, rect, platform }: DimProps) {
  if (settings.dimOthers <= 0) return null;
  const style = {
    "--hl-dim": settings.dimOthers / 100,
    ...(rect
      ? { left: rect.x, top: rect.y, width: rect.width, height: rect.height, borderRadius: radius(settings, platform) }
      : {}),
  } as CSSProperties;
  return <div className={rect ? "hl-dimming" : "hl-dimming hl-dim-all"} style={style} data-testid="highlight-dim" aria-hidden="true" />;
}
