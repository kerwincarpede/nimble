import { memo, useId, type CSSProperties } from "react";
import type { BarPreview } from "../../bar/api";
import { presetValues } from "../../bar/preset";
import { presetStyle } from "../../bar/presetStyle";
import { edgeOf } from "./miniature";
import "./theme-sample.css";

function HaloIsland({ rim }: { rim: string }) {
  return (
    <g>
      <rect x="30" y="-16" width="180" height="32" rx="16" fill="var(--sample-surface)" stroke={`url(#${rim})`} strokeWidth="1.5" />
      <rect x="42" y="-6" width="12" height="12" rx="3.5" fill="var(--sample-ink)" opacity=".8" />
      <circle cx="68" cy="0" r="5.5" fill="none" stroke="var(--sample-ink)" strokeOpacity=".25" strokeWidth="2" />
      <path d="M68 -5.5a5.5 5.5 0 0 1 5.2 7.3" fill="none" stroke="var(--sample-ink)" strokeWidth="2" strokeLinecap="round" />
      <circle cx="100" cy="0" r="3" fill="var(--sample-ink)" opacity=".7" />
      <rect x="108" y="-9" width="24" height="18" rx="9" fill={`url(#${rim})`} />
      <text x="120" y="5" fill="var(--sample-on)">2</text>
      <circle cx="140" cy="0" r="3.2" fill="none" stroke="var(--sample-ink)" strokeOpacity=".55" strokeWidth="1.4" />
      <rect x="156" y="-5" width="16" height="10" rx="2.5" fill="none" stroke="var(--sample-ink)" strokeWidth="1.5" />
      <path d="M159 -2v4M162 -2v4M165 -2v4" stroke="var(--sample-ink)" strokeWidth="1.6" />
      <text x="192" y="5" fontSize="11" fill="var(--sample-ink)">9:41</text>
    </g>
  );
}

export const ThemeSample = memo(function ThemeSample({ bars }: { bars: BarPreview[] }) {
  const rim = `bp-sample-rim-${useId().replace(/[^\w-]/g, "")}`;
  const bar = bars.find(({ display }) => display.layout !== "notch-tab") ?? bars[0];
  if (!bar) return null;
  const { display } = bar;
  const { shape, preset } = display;
  const look = presetStyle(preset);
  const skin = look.data["data-skin"];
  const { cur, curFill, slotR, theme, ink, tint } = presetValues(preset);
  const side = edgeOf(display);
  const rail = side === "left" || side === "right";
  const sleeve = !shape && !rail;
  const groups = !shape || shape.length === "islands" || skin === "monolith";
  const segment = skin === "ember";
  const halo = skin === "halo" && !rail;
  const pill = shape?.length === "fit";
  const active = sleeve ? "#fff" : skin || curFill === "accent" ? "var(--sample-accent)" : "var(--sample-ink)";
  const foreground = sleeve ? "#101218" : skin || curFill === "accent" ? "var(--sample-on)" : "var(--sample-inverse)";
  const style = { ...look.style, "--sample-tint": Math.max(.42, tint) } as CSSProperties;

  return (
    <svg className="bp-sample" viewBox="0 0 240 96" aria-hidden="true" style={style}
      data-skin={skin} data-glass={theme === "glass" || undefined} data-ink={ink} data-edge={side} data-marker={cur}>
      {skin === "halo" && <defs>
        <linearGradient id={rim} x1="0" x2="1" y1="0" y2="0">
          <stop offset="0" stopColor="var(--sample-accent)" />
          <stop offset="1" stopColor="var(--sample-accent-2)" />
        </linearGradient>
      </defs>}
      <path fill="var(--sample-ridge)" d="M0 72 74 20l44 20 46-28 76 34v50H0Z" />
      <path fill="var(--sample-hill)" d="M0 84 96 44l34 12 110-34v74H0Z" />
      <path fill="var(--sample-shade)" d="M0 94 106 64l42 10 92-32v54H0Z" />
      {rail && <g transform={side === "left" ? "translate(52 12)" : "translate(8 12)"}>
        <rect width="180" height="94" rx="7" fill="var(--sample-surface)" opacity=".72" />
        <path d="M12 16h42M12 29h104M12 39h76M12 49h92" stroke="var(--sample-ink)" strokeWidth="4" strokeLinecap="round" opacity=".26" />
      </g>}
      {halo ? <g transform={side === "bottom" ? "translate(0 72)" : "translate(0 24)"}><HaloIsland rim={rim} /></g>
      : <g transform={rail ? `translate(${side === "left" ? 0 : 198} 0)` : "translate(0 48)"}>
        {rail ? <rect width="42" height="96" fill="var(--sample-surface)" /> : groups ? <>
          <rect x="12" y="-17" width="98" height="34" rx={skin ? 9 : !shape ? 8 : 17} fill={!shape ? "black" : "var(--sample-surface)"} />
          <rect x="118" y="-17" width="52" height="34" rx={skin ? 9 : 17} fill="var(--sample-surface)" />
          <rect x="176" y="-17" width="52" height="34" rx={skin ? 9 : 17} fill="var(--sample-surface)" />
        </> : <>
          <rect x={shape.length === "full" ? 0 : 9} y="-18" width={shape.length === "full" ? 240 : 222} height="36"
            rx={pill ? 18 : shape.radius} fill="var(--sample-surface)" />
          {segment && <g transform="skewX(-14)">
            <rect x="12" y="-12" width="98" height="24" rx="3" fill="var(--sample-segment)" />
            <rect x="117" y="-12" width="54" height="24" rx="3" fill="var(--sample-segment)" />
            <path d="M118 11h52" stroke="var(--sample-good)" strokeWidth="2" />
            <rect x="177" y="-12" width="52" height="24" rx="3" fill="var(--sample-high)" />
          </g>}
        </>}
        {[1, 2, 3].map((number) => (
          <g key={number} transform={rail ? `translate(21 ${16 + (number - 1) * 32})` : `translate(${31 + (number - 1) * 30} 0)`}>
            {number === 2 && (rail ? <rect x={side === "left" ? -21 : 18} y="-10" width="3" height="20" fill={active} />
              : cur === "pill" || cur === "ring" ? <rect x="-13" y="-11" width="26" height="22" rx={skin === "monolith" ? 6 : slotR}
                fill={cur === "ring" ? "none" : active} stroke={active} />
              : <rect x={cur === "dot" ? -2 : -9} y="8" width={cur === "dot" ? 4 : 18} height="3" rx="1.5" fill={active} />)}
            <text y="5" fill={number === 2 && cur === "pill" && !rail ? foreground : sleeve ? "#fff" : "var(--sample-ink)"} opacity={number === 3 ? .64 : 1}>{number}</text>
          </g>
        ))}
        {!rail && <g fill="var(--sample-ink)">
          <rect x="130" y="-6" width="24" height="12" rx="3" stroke="currentColor" fill="none" strokeWidth="1.5" />
          <rect x="133" y="-3" width="14" height="6" rx="1" />
          <rect x="156" y="-2" width="2" height="4" rx="1" />
          <text x="202" y="5">9:41</text>
        </g>}
      </g>}
    </svg>
  );
});
