import { memo, useId, type CSSProperties } from "react";
import type { BarPreview } from "../../bar/api";
import { presetValues, type StoredPreset } from "../../bar/preset";
import { presetStyle } from "../../bar/presetStyle";
import type { PaletteOption } from "../../bar/themes/paletteChoices";
import { themeOf, type Appearance } from "../../bar/themes/themes";
import { edgeOf } from "./miniature";
import { FolioSample } from "./samples/FolioSample";
import { TideSample } from "./samples/TideSample";
import { TransitSample } from "./samples/TransitSample";
import "./theme-sample.css";

interface Sample {
  bar?: BarPreview;
  skin?: string;
  palette?: PaletteOption;
  centred?: boolean;
  appearance?: Appearance;
}

const THEME_TOKEN = /^--theme-(dark|light)-/;

function inAppearance(style: Record<string, string>, appearance: Appearance | undefined): Record<string, string> {
  if (!appearance) return style;
  return Object.fromEntries(Object.entries(style).map(([key, value]) => [key, style[key.replace(THEME_TOKEN, `--theme-${appearance}-`)] ?? value]));
}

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

/** Dynamic Capsule: one crystal pill, its double rim, a recessed well of
 * Workspaces with the current one a disc, then the readings and the clock. */
function CapsulePill() {
  return (
    <g>
      <rect x="40" y="-16" width="160" height="32" rx="16" fill="var(--sample-surface)" stroke="var(--sample-accent)" strokeOpacity=".45" />
      <path d="M56 -15.2h128" stroke="#fff" strokeOpacity=".35" strokeLinecap="round" />
      <path d="M56 15.2h128" stroke="var(--sample-accent-2)" strokeOpacity=".5" strokeLinecap="round" />
      <rect x="45" y="-12" width="66" height="24" rx="12" fill="var(--sample-ink)" opacity=".08" />
      <circle cx="57" cy="0" r="10" fill="var(--sample-accent)" />
      <text x="57" y="4.5" textAnchor="middle" fontSize="12" fill="var(--sample-on)">1</text>
      <text x="78" y="4.5" textAnchor="middle" fontSize="12" fill="var(--sample-ink)" opacity=".78">2</text>
      <text x="99" y="4.5" textAnchor="middle" fontSize="12" fill="var(--sample-ink)" opacity=".48">3</text>
      <path d="M118 -6v12M165 -6v12" stroke="var(--sample-ink)" strokeOpacity=".18" />
      <rect x="125" y="-5" width="16" height="10" rx="2.5" fill="none" stroke="var(--sample-good)" strokeWidth="1.5" />
      <rect x="127.5" y="-2.5" width="9" height="5" rx="1" fill="var(--sample-good)" />
      <rect x="149" y="-3" width="10" height="6" rx="1" fill="var(--sample-ink)" opacity=".7" />
      <text x="183" y="4.5" textAnchor="middle" fontSize="11" fontWeight="700" fill="var(--sample-ink)">9:41</text>
    </g>
  );
}

const OVERDRIVE_CELLS = [0, 1, 2, 3, 4, 5];

function OverdriveBand() {
  return (
    <g>
      <rect y="-18" width="240" height="36" fill="var(--sample-surface)" />
      <path d="M39 -18h30l-11 36H28Z" fill="var(--sample-accent)" />
      <path d="M11 11h12M74 11h12" stroke="var(--sample-ink)" strokeWidth="2" opacity=".6" />
      <text x="17" y="5" fill="var(--sample-ink)">1</text>
      <text x="48.5" y="5" fill="var(--sample-on)">2</text>
      <text x="80" y="5" fill="var(--sample-ink)">3</text>
      <rect x="106" y="-7" width="14" height="14" rx="4" fill="var(--sample-ink)" opacity=".8" />
      {OVERDRIVE_CELLS.map((cell) => (
        <path key={cell} d={`M${140 + cell * 7} -6h4.5l-3.6 12h-4.5Z`} fill={cell < 4 ? "var(--sample-accent)" : "var(--sample-track)"} />
      ))}
      <path d="M198 -18h42v36h-53Z" fill="var(--sample-accent)" />
      <text x="216" y="5" fill="var(--sample-on)">9:41</text>
    </g>
  );
}

function OrchidIslands() {
  return (
    <g>
      <rect x="12" y="-15" width="98" height="30" rx="15" fill="var(--sample-surface)" />
      <rect x="125" y="-15" width="48" height="30" rx="15" fill="var(--sample-surface)" />
      <rect x="179" y="-15" width="49" height="30" rx="15" fill="var(--sample-surface)" />
      <rect x="48" y="-11" width="26" height="22" rx="11" fill="var(--sample-accent)" />
      {[33, 61, 89].map((x, index) => (
        <text key={x} x={x} y="5" fill={index === 1 ? "var(--sample-on)" : "var(--sample-ink)"} opacity={index === 2 ? 0.64 : 1}>{index + 1}</text>
      ))}
      <text x="149" y="5" fontSize="13" fill="var(--sample-ink)">9:41</text>
      <circle cx="191" cy="0" r="5.5" fill="var(--sample-accent)" />
      <circle cx="203.5" cy="0" r="5.5" fill="var(--sample-accent-2)" />
      <circle cx="216" cy="0" r="5.5" fill="var(--sample-accent-3)" />
    </g>
  );
}

function Picture({ bar, skin: named, palette, centred = false, appearance }: Sample) {
  const stored = {
    ...bar?.display.preset, ...(named && { skin: named }), ...(palette && { dark: palette.colours?.dark, light: palette.colours?.light }),
  } as StoredPreset;
  const rim = `bp-sample-rim-${useId().replace(/[^\w-]/g, "")}`;
  const theme = themeOf(stored.skin);
  const shape = bar?.display.shape;
  const look = presetStyle(stored);
  const { cur, curFill, slotR, theme: surface, ink, tint } = presetValues(stored);
  const side = bar && !named ? edgeOf(bar.display) : "top";
  const rail = side === "left" || side === "right";
  const sleeve = !theme && !shape && !rail;
  const body = theme?.sample.body;
  const groups = body ? body === "groups" : !shape || shape.length === "islands";
  const wedge = body === "wedge" && !rail && !centred;
  const full = body === "segments" || body === "wedge" || body === "names" || body === "route" || shape?.length === "full";
  const island = body === "island" && !rail && !centred;
  const capsule = body === "pill" && !rail && !centred;
  const islands = body === "islands" && !rail && !centred;
  const own = rail || centred ? null : body === "names" ? <FolioSample /> : body === "route" ? <TransitSample /> : body === "discs" ? <TideSample rim={rim} /> : null;
  const pill = shape?.length === "fit";
  const active = sleeve ? "#fff" : theme || curFill === "accent" ? "var(--sample-accent)" : "var(--sample-ink)";
  const foreground = sleeve ? "#101218" : theme || curFill === "accent" ? "var(--sample-on)" : "var(--sample-inverse)";
  const style = { ...inAppearance(look.style, appearance), "--sample-tint": Math.max(.42, tint) } as CSSProperties;
  const first = centred ? 90 : 31;

  return (
    <svg className="bp-sample" viewBox="0 0 240 96" aria-hidden="true" style={style} data-appearance={appearance}
      data-skin={theme?.id} data-glass={surface === "glass" || undefined} data-ink={ink} data-edge={side} data-marker={cur} data-centred={centred || undefined}>
      {(body === "island" || body === "discs") && <defs>
        <linearGradient id={rim} x1="0" x2="1" y1="0" y2="0">
          <stop offset="0" stopColor="var(--sample-accent)" />
          <stop offset="1" stopColor={body === "discs" ? "var(--sample-accent-3)" : "var(--sample-accent-2)"} />
        </linearGradient>
      </defs>}
      <path fill="var(--sample-ridge)" d="M0 72 74 20l44 20 46-28 76 34v50H0Z" />
      <path fill="var(--sample-hill)" d="M0 84 96 44l34 12 110-34v74H0Z" />
      <path fill="var(--sample-shade)" d="M0 94 106 64l42 10 92-32v54H0Z" />
      {rail && <g transform={side === "left" ? "translate(52 12)" : "translate(8 12)"}>
        <rect width="180" height="94" rx="7" fill="var(--sample-surface)" opacity=".72" />
        <path d="M12 16h42M12 29h104M12 39h76M12 49h92" stroke="var(--sample-ink)" strokeWidth="4" strokeLinecap="round" opacity=".26" />
      </g>}
      {own ? <g transform="translate(0 48)">{own}</g>
      : capsule ? <g transform={side === "bottom" ? "translate(0 72)" : "translate(0 24)"}><CapsulePill /></g>
      : island ? <g transform={side === "bottom" ? "translate(0 72)" : "translate(0 24)"}><HaloIsland rim={rim} /></g>
      : islands ? <g transform={side === "bottom" ? "translate(0 72)" : "translate(0 24)"}><OrchidIslands /></g>
      : wedge ? <g transform="translate(0 48)"><OverdriveBand /></g>
      : <g transform={rail ? `translate(${side === "left" ? 0 : 198} 0)` : "translate(0 48)"}>
        {rail ? <rect width="42" height="96" fill="var(--sample-surface)" />
          : centred ? <rect x="66" y="-17" width="108" height="34" rx="17" fill="var(--sample-surface)" />
          : groups ? <>
            <rect x="12" y="-17" width="98" height="34" rx={theme ? 9 : !shape ? 8 : 17} fill={sleeve ? "black" : "var(--sample-surface)"} />
            <rect x="118" y="-17" width="52" height="34" rx={theme ? 9 : 17} fill="var(--sample-surface)" />
            <rect x="176" y="-17" width="52" height="34" rx={theme ? 9 : 17} fill="var(--sample-surface)" />
          </> : <>
            <rect x={full ? 0 : 9} y="-18" width={full ? 240 : 222} height="36" rx={full ? 0 : pill ? 18 : shape?.radius} fill="var(--sample-surface)" />
            {body === "segments" && <g transform="skewX(-14)">
              <rect x="12" y="-12" width="98" height="24" rx="3" fill="var(--sample-segment)" />
              <rect x="117" y="-12" width="54" height="24" rx="3" fill="var(--sample-segment)" />
              <path d="M118 11h52" stroke="var(--sample-good)" strokeWidth="2" />
              <rect x="177" y="-12" width="52" height="24" rx="3" fill="var(--sample-high)" />
            </g>}
          </>}
        {[1, 2, 3].map((number) => (
          <g key={number} transform={rail ? `translate(21 ${16 + (number - 1) * 32})` : `translate(${first + (number - 1) * 30} 0)`}>
            {number === 2 && (rail ? <rect x={side === "left" ? -21 : 18} y="-10" width="3" height="20" fill={active} />
              : cur === "pill" || cur === "ring" ? <rect x="-13" y="-11" width="26" height="22" rx={centred ? 11 : theme?.sample.markerRadius ?? slotR}
                fill={cur === "ring" ? "none" : active} stroke={active} />
              : <rect x={cur === "dot" ? -2 : -9} y="8" width={cur === "dot" ? 4 : 18} height="3" rx="1.5" fill={active} />)}
            <text y="5" fill={number === 2 && cur === "pill" && !rail ? foreground : sleeve ? "#fff" : "var(--sample-ink)"} opacity={number === 3 ? .64 : 1}>{number}</text>
          </g>
        ))}
        {!rail && !centred && <g fill="var(--sample-ink)">
          <rect x="130" y="-6" width="24" height="12" rx="3" stroke="currentColor" fill="none" strokeWidth="1.5" />
          <rect x="133" y="-3" width="14" height="6" rx="1" />
          <rect x="156" y="-2" width="2" height="4" rx="1" />
          <text x="202" y="5">9:41</text>
        </g>}
      </g>}
    </svg>
  );
}

export const ThemeSample = memo(function ThemeSample({ split = false, ...sample }: Omit<Sample, "appearance"> & { split?: boolean }) {
  if (!split) return <Picture {...sample} />;
  return <span className="bp-sample-split"><Picture {...sample} appearance="dark" /><Picture {...sample} appearance="light" /></span>;
});
