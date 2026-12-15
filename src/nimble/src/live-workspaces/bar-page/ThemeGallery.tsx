import { useId } from "react";
import { Icon } from "../../app/icons";
import { moveRadio } from "../../app/radioGroup";
import type { BarDisplayStatus, PresetProblem, PresetSummary } from "../../bar/api";
import { BarShape } from "./BarShape";
import { SidePart } from "./SidePart";
import { ThemeSample } from "./ThemeSample";
import { unplaceable } from "./words";

function Tile({ preset, display, checked, focusable, isDefault, many, onChoose, onPreview }: {
  preset: PresetSummary;
  display: BarDisplayStatus;
  checked: boolean;
  focusable: boolean;
  isDefault: boolean;
  many: boolean;
  onChoose: () => void;
  onPreview: (preset: string | null) => void;
}) {
  const id = useId();
  const bars = display.previews[preset.id] ?? [];
  const blocked = unplaceable(preset, many);
  const line = blocked ?? (preset.source === "file" ? `presets/${preset.id}.toml` : preset.blurb);
  return (
    <div className="bp-tile" data-checked={checked || undefined} data-blocked={blocked ? true : undefined}>
      <button type="button" role="radio" aria-checked={checked} aria-disabled={blocked ? true : undefined} tabIndex={focusable ? 0 : -1}
        aria-label={preset.name} aria-describedby={`${id}-line${isDefault ? ` ${id}-badge` : ""}`} title={blocked ?? undefined}
        onClick={blocked ? undefined : onChoose} onPointerEnter={() => onPreview(blocked ? null : preset.id)} onFocus={() => onPreview(blocked ? null : preset.id)}>
        <span className="bp-thumb"><ThemeSample bars={bars} /></span>
        <span className="bp-name">
          <span>{preset.name}</span>
          {isDefault && <span id={`${id}-badge`} className="badge">Default</span>}
          {blocked && <span className="map-tag warn">Unavailable</span>}
          {checked && <Icon name="check" className="bp-check" />}
          {!!bars.length && <BarShape size={display.size} bars={bars} />}
        </span>
        <span id={`${id}-line`} className="bp-line">{line}</span>
      </button>
    </div>
  );
}

function ProblemTile({ problem }: { problem: PresetProblem }) {
  return (
    <div className="bp-tile problem">
      <button type="button" role="radio" aria-checked={false} aria-disabled tabIndex={-1} aria-label={`${problem.file}, can’t be read`} title={problem.message}>
        <span className="bp-thumb"><Icon name="warn" /></span>
        <span className="bp-name"><span>{problem.file}</span></span>
        <span className="bp-line">Can’t be read</span>
      </button>
    </div>
  );
}

export default function ThemeGallery({ display, presets, problems, many, onChoose, onFolder, onPreview }: {
  display: BarDisplayStatus;
  presets: PresetSummary[];
  problems: PresetProblem[];
  many: boolean;
  onChoose: (preset: PresetSummary) => void;
  onFolder: () => void;
  onPreview: (preset: string | null) => void;
}) {
  const { using, defaultChoice } = display;
  const shipped = presets.filter((preset) => preset.source === "shipped");
  const files = presets.filter((preset) => preset.source === "file");
  const focusable = presets.find((preset) => preset.id === using.preset && !unplaceable(preset, many)) ?? presets.find((preset) => !unplaceable(preset, many));
  const tile = (preset: PresetSummary) => <Tile key={preset.id} preset={preset} display={display} many={many}
    checked={using.preset === preset.id} focusable={preset === focusable} isDefault={preset.id === defaultChoice.preset}
    onChoose={() => onChoose(preset)} onPreview={onPreview} />;
  return (
    <SidePart id="ws-bar-preset" title="Theme" note={`For ${display.name}`}>
      <div className="bp-choices" role="radiogroup" aria-label={`Theme for ${display.name}`} onKeyDown={moveRadio}
        onPointerLeave={() => onPreview(null)} onBlur={(event) => { if (!event.currentTarget.contains(event.relatedTarget)) onPreview(null); }}>
        <div className="bp-gallery">{shipped.map(tile)}</div>
        {(files.length > 0 || problems.length > 0) && <>
          <div className="wp-sub-h"><h3>Your themes</h3></div>
          <div className="bp-gallery">
            {files.map(tile)}
            {problems.map((problem) => <ProblemTile key={problem.file} problem={problem} />)}
          </div>
        </>}
      </div>
      <p className="bp-folder">
        <Icon name="folder" />
        <span>{files.length + problems.length > 0 ? <>Put another theme file in the <b>presets</b> folder.</> : <>Put a theme file in the <b>presets</b> folder and it shows here.</>}</span>
        <button type="button" className="link-btn" onClick={onFolder}>Open presets folder</button>
      </p>
    </SidePart>
  );
}
