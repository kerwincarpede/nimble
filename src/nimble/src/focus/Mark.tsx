import type { CSSProperties } from "react";
import { markColor, markOffset, radius, type HighlightRect, type HighlightSettings } from "./highlight";
import "./focus.css";

interface Props {
  settings: HighlightSettings;
  rect: HighlightRect;
  deskColor: string | null;
  platform: string;
}

export default function Mark({ settings, rect, deskColor, platform }: Props) {
  const out = markOffset(settings);
  const r = radius(settings, platform);
  const style = {
    left: rect.x - out,
    top: rect.y - out,
    width: rect.width + out * 2,
    height: rect.height + out * 2,
    "--hl-color": markColor(settings, deskColor),
    "--hl-w": `${settings.width}px`,
    "--hl-r": `${r + out}px`,
    "--hl-o": settings.opacity / 100,
    "--hl-blend": settings.blend / 100,
  } as CSSProperties;
  return <div className={`hl-mark hl-${settings.mark} hl-${settings.motion}`} style={style} data-testid="highlight-mark" aria-hidden="true" />;
}
