import type { CSSProperties } from "react";
import { markColor, markOffset, radius, type HighlightRect, type Look, type ThemeAccent } from "./highlight";
import "./focus.css";

interface Props {
  look: Look;
  accent: ThemeAccent;
  rect: HighlightRect;
  platform: string;
  autoRadius?: number;
  deskColor?: string | null;
}

export default function Mark({ look, accent, rect, platform, autoRadius, deskColor = "var(--c1)" }: Props) {
  const out = markOffset(look);
  const r = radius(look, platform, autoRadius);
  const style = {
    left: rect.x - out,
    top: rect.y - out,
    width: rect.width + out * 2,
    height: rect.height + out * 2,
    "--hl-color": markColor(look.color, accent, deskColor),
    "--hl-w": `${look.width}px`,
    "--hl-r": `${r + out}px`,
    "--hl-o": look.opacity / 100,
    "--hl-blend": look.blend / 100,
  } as CSSProperties;
  return <div className={`hl-mark hl-${look.mark} hl-${look.motion}`} style={style} data-testid="highlight-mark" aria-hidden="true" />;
}
