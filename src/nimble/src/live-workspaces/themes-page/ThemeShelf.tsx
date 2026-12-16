import { Icon } from "../../app/icons";
import type { BarDisplayStatus, BarPreview, BarSettingsStatus, PresetSummary } from "../../bar/api";
import { paletteOf } from "../../bar/themes/paletteChoices";
import { themeOf } from "../../bar/themes/themes";
import { ThemeSample } from "../bar-page/ThemeSample";
import { unplaceable } from "../bar-page/words";
import Shelf, { type ShelfItem } from "./Shelf";
import type { Undo } from "./useChanges";

function sampleBar(display: BarDisplayStatus | undefined, id: string): BarPreview | undefined {
  const bars = display?.previews[id] ?? [];
  return bars.find((bar) => bar.display.layout !== "notch-tab") ?? bars[0];
}

function art(preset: PresetSummary, status: BarSettingsStatus) {
  const bar = sampleBar(status.displays[0], preset.id);
  const theme = preset.source === "shipped" ? themeOf(preset.id) : null;
  return <ThemeSample bar={bar} skin={theme?.id} palette={theme && !bar ? paletteOf(theme, status.palettes[theme.id]) : undefined}
    centred={preset.zones.join() === "centre"} />;
}

export default function ThemeShelf({ status, undo, onChoose, onPreview, onFolder }: {
  status: BarSettingsStatus;
  undo?: Undo;
  onChoose: (preset: PresetSummary) => void;
  onPreview: (id: string | null) => void;
  onFolder: () => void;
}) {
  const { presets, presetProblems: problems } = status;
  const files = presets.filter((preset) => preset.source === "file");
  const items: ShelfItem[] = [
    ...[...presets.filter((preset) => preset.source === "shipped"), ...files].map((preset) => ({
      id: preset.id, name: preset.name, art: art(preset, status),
      line: preset.source === "file" ? `presets/${preset.id}.toml` : preset.blurb,
      tag: preset.source === "file" ? "Yours" : undefined,
      blocked: unplaceable(preset, status.displays.length > 1) ?? undefined,
    })),
    ...problems.map(({ file, message }) => ({ id: `problem ${file}`, name: file, art: <Icon name="warn" />, line: "Can’t be read", unreadable: message })),
  ];
  return (
    <Shelf id="ws-theme" title="Theme" scope="Every display" more="themes" items={items} value={status.theme} undo={undo} onPreview={onPreview}
      onChoose={(id) => {
        const preset = presets.find((entry) => entry.id === id);
        if (preset) onChoose(preset);
      }}>
      <p className="tp-folder">
        <Icon name="folder" />
        <span>{files.length + problems.length > 0 ? <>Put another theme file in the <b>presets</b> folder.</> : <>Put a theme file in the <b>presets</b> folder and it shows here.</>}</span>
        <button type="button" className="link-btn" onClick={onFolder}>Open presets folder</button>
      </p>
    </Shelf>
  );
}
