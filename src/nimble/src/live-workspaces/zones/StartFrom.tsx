import { useId } from "react";
import Dropdown from "../../app/Dropdown";
import { PRESETS, type ZoneLayout } from "./presets";
import ZoneThumbnail from "./ZoneThumbnail";

export default function StartFrom({ current, edited, saved, portrait, onChoose, compact = false }: {
  current: string;
  edited: boolean;
  saved: ZoneLayout[];
  portrait: boolean;
  onChoose: (layout: string) => void;
  compact?: boolean;
}) {
  const id = useId();
  return compact ? <div className="zone-start-compact">
    <span className="zone-caption">Start from</span>
    <Dropdown label="Start from" className="sm" value={edited ? "" : current} onChange={onChoose} placeholder="Current edits"
      options={[...PRESETS, ...saved].map((layout) => ({ value: layout.id, label: layout.name }))} />
  </div> : <div className="zone-start">
    <span className="zone-caption">Start from</span>
    <div className="zone-presets" role="radiogroup" aria-label="Start from">
      {PRESETS.map((layout) => <label key={layout.id} className="zone-preset">
        <input type="radio" name={id} checked={layout.id === current && !edited} onChange={() => onChoose(layout.id)} />
        <ZoneThumbnail zones={layout.zones} portrait={portrait} />
        <span>{layout.name}</span>
      </label>)}
    </div>
    {saved.length > 0 && <Dropdown label="Your layouts" className="sm" placeholder="Your layouts…"
      value={!edited && saved.some(({ id }) => id === current) ? current : ""} onChange={onChoose}
      options={saved.map((layout) => ({ value: layout.id, label: layout.name }))} />}
  </div>;
}
