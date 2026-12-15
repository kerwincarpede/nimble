import { moveRadio } from "../../app/radioGroup";
import type { PaletteChange, PaletteChoices } from "../../bar/api";
import palettes from "../../bar/themes/palettes.json";
import { themeOf } from "../../bar/themes/themes";
import { Card } from "../PageParts";

export default function PalettePicker({ preset, choices, onChoose }: {
  preset: string;
  choices?: PaletteChoices;
  onChoose: (change: PaletteChange) => void;
}) {
  const theme = themeOf(preset);
  if (!theme) return null;
  const skin = theme.id;
  const options = [{ name: "", ...theme.palettes }, ...Object.entries(palettes[skin]).map(([name, pair]) => ({ name, ...pair }))];
  const selected = options.find((option) => option.name === choices?.[skin]) ?? options[0];
  return (
    <Card id="ws-bar-palette" title="Colour palette" note={`For all displays using ${theme.name}`}>
      <div className="bp-palettes" role="radiogroup" aria-label={`${theme.name} palette`} onKeyDown={moveRadio}>
        {options.map((option) => (
          <button key={option.name} type="button" role="radio" aria-checked={option === selected}
            tabIndex={option === selected ? 0 : -1} onClick={() => onChoose({ skin, name: option.name })}>
            <span className="bp-pair" aria-hidden="true">
              {(["dark", "light"] as const).map((mode) => (
                <span key={mode} style={{ background: option[mode].surface, color: option[mode].accent }}>
                  <i /><i style={{ color: option[mode].ink }} />
                </span>
              ))}
            </span>
            <span>{option.name || "Original"}</span>
          </button>
        ))}
      </div>
      <p className="wp-card-note">The last palette you choose sets the window focus colour. Colours in settings.toml take priority.</p>
    </Card>
  );
}
