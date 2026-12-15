import type { PresetSummary } from "../../bar/api";
import { paletteOf, paletteOptions } from "../../bar/themes/paletteChoices";
import type { Theme } from "../../bar/themes/themes";
import { ThemeSample } from "../bar-page/ThemeSample";
import Shelf from "./Shelf";
import type { Undo } from "./useChanges";

const ORIGINAL_ID = "original";

export default function ColourShelf({ theme, preset, palette, undo, onChoose }: {
  theme: Theme;
  preset: PresetSummary;
  palette?: string;
  undo?: Undo;
  onChoose: (name: string) => void;
}) {
  const options = paletteOptions(theme);
  if (options.length < 2) return null;
  const centred = preset.zones.join() === "centre";
  return (
    <Shelf id="ws-theme-colours" title={`${preset.name} colours`} scope="Every display" more="colours" wrap value={paletteOf(theme, palette).name || ORIGINAL_ID} undo={undo}
      items={options.map((option) => ({ id: option.name || ORIGINAL_ID, name: option.title, art: <ThemeSample skin={theme.id} palette={option} centred={centred} split /> }))}
      onChoose={(id) => onChoose(id === ORIGINAL_ID ? "" : id)} />
  );
}
