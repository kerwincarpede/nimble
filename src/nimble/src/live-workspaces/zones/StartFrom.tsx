import { useId } from "react";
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
  return compact ? <label className="zone-start-compact">
    <span className="zone-caption">Start from</span>
    <select aria-label="Start from" value={edited ? "" : current} onChange={(event) => onChoose(event.currentTarget.value)}>
      {edited && <option value="" disabled>Current edits</option>}
      {[...PRESETS, ...saved].map((layout) => <option key={layout.id} value={layout.id}>{layout.name}</option>)}
    </select>
  </label> : <div className="zone-start">
    <span className="zone-caption">Start from</span>
    <div className="zone-presets" role="radiogroup" aria-label="Start from">
      {PRESETS.map((layout) => <label key={layout.id} className="zone-preset">
        <input type="radio" name={id} checked={layout.id === current && !edited} onChange={() => onChoose(layout.id)} />
        <ZoneThumbnail zones={layout.zones} portrait={portrait} />
        <span>{layout.name}</span>
      </label>)}
    </div>
    {saved.length > 0 && <select aria-label="Your layouts" value={!edited && saved.some(({ id }) => id === current) ? current : ""}
      onChange={(event) => { if (event.currentTarget.value) onChoose(event.currentTarget.value); }}>
      <option value="" disabled>Your layouts…</option>
      {saved.map((layout) => <option key={layout.id} value={layout.id}>{layout.name}</option>)}
    </select>}
  </div>;
}
