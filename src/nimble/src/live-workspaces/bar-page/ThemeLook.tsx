import { useEffect, useRef, useState, type CSSProperties } from "react";
import { moveRadio } from "../../app/radioGroup";
import type { FocusOpacities, FocusOpacityChange, PaletteChange, PaletteChoices } from "../../bar/api";
import palettes from "../../bar/themes/palettes.json";
import { themeOf } from "../../bar/themes/themes";
import { SidePart } from "./SidePart";

const SAVE_DELAY = 300;
const MIN_OPACITY = 10;

function useDraft(value: number, onChange: (value: number) => void) {
  const [draft, setDraft] = useState<number | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const pending = useRef<number | null>(null);
  const commit = useRef(onChange);
  useEffect(() => { commit.current = onChange; });
  useEffect(() => () => {
    window.clearTimeout(timer.current);
    if (pending.current !== null) commit.current(pending.current);
  }, []);
  const change = (next: number) => {
    setDraft(next);
    pending.current = next;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      pending.current = null;
      setDraft(null);
      commit.current(next);
    }, SAVE_DELAY);
  };
  return [draft ?? value, change, draft !== null] as const;
}

type Pair = { surface: string; accent: string; accent2?: string };

const swatch = (pair: Pair) => pair.accent2 ? `linear-gradient(135deg, ${pair.accent}, ${pair.accent2})` : pair.accent;

export default function ThemeLook({ preset, choices, focusOpacity, focusOpacityLight, onPalette, onFocusOpacity }: {
  preset: string;
  choices?: PaletteChoices;
  focusOpacity?: FocusOpacities;
  focusOpacityLight?: FocusOpacities;
  onPalette: (change: PaletteChange) => void;
  onFocusOpacity: (change: FocusOpacityChange) => void;
}) {
  const theme = themeOf(preset);
  const skin = theme?.id ?? "monolith";
  const [opacity, setOpacity, drafting] = useDraft(focusOpacity?.[skin] ?? 100, (value) => onFocusOpacity({ skin, opacity: value }));
  if (!theme) return null;
  const listed: [string, { dark: Pair; light: Pair }][] = Object.entries(palettes[skin]);
  const options = [{ name: "", ...theme.palettes }, ...listed.map(([name, pair]) => ({ name, ...pair }))];
  const selected = options.find((option) => option.name === choices?.[skin]) ?? options[0];
  const focusFollows = choices?.focus === skin;
  const followed = themeOf(choices?.focus)?.name;
  const shown = { dark: opacity, light: drafting ? opacity : focusOpacityLight?.[skin] ?? opacity };
  return (
    <SidePart id="ws-bar-look" title={`${theme.name} colours`} note={`Every display using ${theme.name}`}>
      <div className="bp-palettes" role="radiogroup" aria-label={`${theme.name} palette`} onKeyDown={moveRadio}>
        {options.map((option) => (
          <button key={option.name} type="button" role="radio" aria-checked={option === selected} title={option.name || "Original"}
            tabIndex={option === selected ? 0 : -1} onClick={() => onPalette({ skin, name: option.name })}>
            <span className="bp-pair" aria-hidden="true">
              {(["dark", "light"] as const).map((mode) => (
                <span key={mode} style={{ background: option[mode].surface, color: option[mode].accent }}><i style={{ background: swatch(option[mode]) }} /></span>
              ))}
            </span>
            <span>{option.name || "Original"}</span>
          </button>
        ))}
      </div>
      <div className="bp-focus">
        <span className="bp-focus-swatch" aria-hidden="true">
          {(["dark", "light"] as const).map((mode) => <span key={mode} style={{ background: selected[mode].surface,
            "--ring": `color-mix(in srgb, ${selected[mode].accent} ${shown[mode]}%, transparent)` } as CSSProperties}><i /></span>)}
        </span>
        <div className="bp-focus-text">
          <b>Window focus</b>
          <small>{focusFollows ? `Drawn in ${theme.name}’s accent on every display.`
            : `${followed ? `Drawn in ${followed}’s accent` : "Uses the Focus highlight colour"}. Choose a palette here to use ${theme.name}’s.`}
          {shown.light !== shown.dark && ` ${shown.light}% on light.`}</small>
        </div>
        <span className="bp-range">
          <input type="range" aria-label={`${theme.name} focus opacity`} min={MIN_OPACITY} max={100} step={5} value={opacity}
            style={{ "--p": `${(opacity - MIN_OPACITY) / (100 - MIN_OPACITY) * 100}%` } as CSSProperties} onChange={(event) => setOpacity(Number(event.target.value))} />
          <output className="mono">{opacity}%</output>
        </span>
      </div>
    </SidePart>
  );
}
