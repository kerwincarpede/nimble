import type { CSSProperties } from "react";
import { framedRect, markClassName, markColor, markOffset, radius, type HighlightRect, type HighlightSettings, type HighlightState } from "./highlight";
import "./focus.css";

interface Props {
  settings: HighlightSettings;
  rect: HighlightRect;
  deskColor: string | null;
  signal: HighlightState["signal"];
  platform: string;
  solid?: boolean;
  moving?: boolean;
  fill?: number;
  within?: { width: number; height: number };
}

export default function Mark({ settings, rect, deskColor, signal, platform, solid = false, moving = false, fill, within }: Props) {
  const out = markOffset(settings);
  const r = radius(settings, platform);
  const frame = framedRect(rect, out, within);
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
  return <div className={markClassName(settings, signal, solid, moving)} style={style} data-testid="highlight-mark" aria-hidden="true" />;
}
