import { useId } from "react";
import { Icon } from "../../app/icons";
import { moveRadio } from "../../app/radioGroup";
import type { BarDisplayStatus, BarPosition, PresetProblem, PresetSummary } from "../../bar/api";
import { Card } from "../PageParts";
import { ThemeSample } from "./ThemeSample";
import { BarShape } from "./BarShape";
import PositionChoice from "./PositionChoice";
import { KIND, POSITION_NAME, presetName, shownPosition, unplaceable } from "./words";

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

function FolderTile({ others, onFolder }: { others: boolean; onFolder: () => void }) {
  const id = useId();
  return (
    <div className="bp-tile bp-add">
      <button type="button" aria-label="Open presets folder" aria-describedby={`${id}-hint`} onClick={onFolder}>
        <span className="bp-thumb">
          <Icon name="folder" />
          <span id={`${id}-hint`}>{others ? <>Put another theme file in the <b>presets</b> folder.</> : <>Put a theme file in the <b>presets</b> folder and it shows here.</>}</span>
        </span>
        <span className="bp-name"><span>Your own</span></span>
        <span className="bp-line">Open presets folder</span>
      </button>
    </div>
  );
}

export default function PresetCard({ display, presets, problems, many, onChoose, onDefault, onPosition, onEveryDisplay, onFolder, onPreview, announcement, undo }: {
  display: BarDisplayStatus;
  presets: PresetSummary[];
  problems: PresetProblem[];
  many: boolean;
  onChoose: (preset: PresetSummary) => void;
  onDefault: () => void;
  onPosition: (position: BarPosition) => void;
  onEveryDisplay: () => void;
  onFolder: () => void;
  onPreview: (preset: string | null) => void;
  announcement: string;
  undo?: { last: boolean; run: () => void };
}) {
  const { using, defaultChoice } = display;
  const kind = KIND[display.kind];
  const shipped = presets.filter((preset) => preset.source === "shipped");
  const files = presets.filter((preset) => preset.source === "file");
  const chosen = (preset: PresetSummary) => using.explicit && using.preset === preset.id;
  const current = presets.find((preset) => preset.id === using.preset);
  const tile = (preset: PresetSummary) => <Tile key={preset.id} preset={preset} display={display} many={many}
    checked={chosen(preset)} focusable={chosen(preset)} isDefault={preset.id === defaultChoice.preset} onChoose={() => onChoose(preset)} onPreview={onPreview} />;
  const anyChosen = presets.some(chosen);
  const inheritId = useId();
  const sameAsDefault = using.preset === defaultChoice.preset && using.position === defaultChoice.position;
  return (
    <Card id="ws-bar-preset" title="Theme" className="bp-preset"
      tools={<span className="bp-theme-tools">
        {undo && <button type="button" className="btn sm ghost" onClick={(event) => {
          if (undo.last) event.currentTarget.closest("section")?.focus();
          undo.run();
        }}><Icon name="undo" />Undo</button>}
        <PositionChoice preset={current} value={shownPosition(display, many)} many={many} onChange={onPosition} />
      </span>}>
      <p className="visually-hidden" role="status">{announcement}</p>
      {display.fallback && <p className="notice warn" role="status"><Icon name="warn" /><span>{display.fallback}</span></p>}
      <div className="bp-choices" role="radiogroup" aria-label={`Theme for ${display.name}`} onKeyDown={moveRadio}
        onPointerLeave={() => onPreview(null)} onBlur={(event) => { if (!event.currentTarget.contains(event.relatedTarget)) onPreview(null); }}>
        <button type="button" role="radio" className="bp-inherit" aria-checked={!using.explicit} tabIndex={using.explicit && anyChosen ? -1 : 0}
          aria-labelledby={`${inheritId}-name`} aria-describedby={`${inheritId}-kind`} onClick={onDefault} onPointerEnter={() => onPreview(null)}>
          <span className="bp-radio" aria-hidden="true" />
          <strong id={`${inheritId}-name`}>Use the default · {presetName(presets, defaultChoice.preset)}, {POSITION_NAME[defaultChoice.position]}</strong>
          <small id={`${inheritId}-kind`}>{kind.title}</small>
        </button>
        <div className="bp-gallery">
          {shipped.map(tile)}
          <FolderTile others={files.length + problems.length > 0} onFolder={onFolder} />
        </div>
        {(files.length > 0 || problems.length > 0) && <>
          <div className="wp-sub-h"><h3>Your themes</h3></div>
          <div className="bp-gallery">
            {files.map(tile)}
            {problems.map((problem) => <ProblemTile key={problem.file} problem={problem} />)}
          </div>
        </>}
      </div>
      {using.explicit && !sameAsDefault && <p className="bp-own">
        <Icon name="info" />
        <span>{display.name} has its own theme. Other {kind.many} use {presetName(presets, defaultChoice.preset)}.</span>
        {!(current && unplaceable(current, many)) && <button type="button" className="link-btn" onClick={onEveryDisplay}>
          Use {presetName(presets, using.preset)} on every {kind.one}
        </button>}
      </p>}
    </Card>
  );
}
