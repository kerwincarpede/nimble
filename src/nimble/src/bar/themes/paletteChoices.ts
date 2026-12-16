import palettes from "./palettes.json";
import type { Appearance, Theme, ThemePalette } from "./themes";

export interface PaletteOption {
  name: string;
  title: string;
  colours?: Record<Appearance, Partial<ThemePalette>>;
}

const NAMED: Record<string, Record<string, Record<Appearance, Partial<ThemePalette>>>> = palettes;
export const ORIGINAL = "Original";

export function paletteOptions(theme: Theme): PaletteOption[] {
  return [{ name: "", title: ORIGINAL }, ...Object.entries(NAMED[theme.id] ?? {}).map(([name, colours]) => ({ name, title: name, colours }))];
}

export function paletteOf(theme: Theme, name: string | undefined): PaletteOption {
  const options = paletteOptions(theme);
  return options.find((option) => option.name === name) ?? options[0];
}
