import { useId, useRef, useState } from "react";
import { Icon } from "../../app/icons";
import { mergeBounds, neighbours, type Axis } from "./edits";
import { zoneFrame, WARN_SIZE, type ZoneGeometry } from "./geometry";
import { MIN_ZONE, type Zone, type ZoneLayout } from "./presets";

import { joinNames } from "./settings";

const ORDINALS = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth"];

function ordinal(number: number): string {
  if (number <= ORDINALS.length) return ORDINALS[number - 1];
  const ends = number % 100 >= 11 && number % 100 <= 13 ? "th" : (["th", "st", "nd", "rd"][number % 10] ?? "th");
  return `${number}${ends}`;
}

function SizeInput({ label, size, onCommit }: { label: string; size: number; onCommit: (size: number) => void }) {
  const id = useId();
  const [value, setValue] = useState<string | null>(null);
  const edited = useRef(false);
  return <span className="zone-size-input">
    <label htmlFor={id}>{label}</label>
    <span>
      <input id={id} type="number" inputMode="numeric" min={1} step={1} value={value ?? size}
        onChange={(event) => { edited.current = true; setValue(event.currentTarget.value); }}
        onBlur={(event) => {
          const next = event.currentTarget.valueAsNumber;
          if (edited.current && Number.isSafeInteger(next) && next > 0 && next !== size) onCommit(next);
          edited.current = false;
          setValue(null);
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            event.preventDefault();
            event.currentTarget.blur();
            event.currentTarget.focus();
          } else if (event.key === "Escape" && value !== null) {
            event.preventDefault();
            event.stopPropagation();
            edited.current = false;
            setValue(null);
          }
        }} />
      <span aria-hidden="true">pt</span>
    </span>
  </span>;
}

function LayoutName({ name, onRename }: { name: string; onRename: (name: string) => void }) {
  const [value, setValue] = useState<string | null>(null);
  const commit = (text: string) => {
    const next = text.trim();
    setValue(null);
    if (next && next !== name) onRename(next);
  };
  return <input className="zone-layout-name" aria-label="Layout name" value={value ?? name} maxLength={60}
    onChange={(event) => setValue(event.currentTarget.value)}
    onBlur={(event) => commit(event.currentTarget.value)}
    onKeyDown={(event) => {
      if (event.key === "Enter") {
        event.preventDefault();
        commit(event.currentTarget.value);
      } else if (event.key === "Escape" && value !== null) {
        event.preventDefault();
        event.stopPropagation();
        setValue(null);
      }
    }} />;
}

export default function ZoneSelection({ layout, zones, selected, edited, geometry, onRename, onSaveAs, onSplit, onMerge, onRemove, onSize, onOrder, macos, compact = false }: {
  layout: ZoneLayout;
  zones: Zone[];
  selected: string[];
  edited: boolean;
  geometry: ZoneGeometry;
  onRename?: (name: string) => void;
  onSaveAs?: () => void;
  onSplit: (zone: Zone, axis: Axis, fraction: number) => void;
  onMerge: (ids: string[]) => void;
  onRemove: (id: string) => void;
  onSize: (zone: Zone, axis: Axis, size: number) => void;
  onOrder: (id: string, direction: -1 | 1) => void;
  macos: boolean;
  compact?: boolean;
}) {
  const group = zones.filter((zone) => selected.includes(zone.id));
  const zone = group[0];
  const number = (zone: Zone) => zones.indexOf(zone) + 1;
  const panelHeader = (title: string, subtitle: string) => <header><h3>{title}</h3><p>{subtitle}</p></header>;
  if (group.length > 1) {
    const merge = mergeBounds(zones, selected);
    const ordinals = group.map(number);
    const list = joinNames(ordinals.map(String));
    return <div className="zone-selection">
      {panelHeader(`Zones ${list}`, merge ? `Merged, they keep number ${ordinals[0]}` : "They don’t make a rectangle, so they can’t merge.")}
      {merge && <button type="button" className="btn ink" onClick={() => onMerge(selected)}>Merge</button>}
    </div>;
  }
  if (!zone) return compact ? null : <div className="zone-selection">
    {onRename ? <header className="zone-layout-head">
      <LayoutName key={layout.id} name={layout.name} onRename={onRename} />
      <p>{edited && <span className="zone-edited">Edited · </span>}{zones.length} {zones.length === 1 ? "zone" : "zones"}. Numbers are the order new windows fill.</p>
      {onSaveAs && <button type="button" className="btn sm" onClick={onSaveAs}>Save as a new layout</button>}
    </header> : panelHeader(layout.name + (edited ? " · Edited" : ""), `${zones.length} ${zones.length === 1 ? "zone" : "zones"}. Numbers are the order new windows fill.`)}
    <ul className="zone-how">
      <li><strong>Click inside a zone</strong> to slice it where the dashed line shows. Hold <kbd className="kc xs">{macos ? "⇧" : "Shift"}</kbd> to slice the other way.</li>
      <li><strong>Drag across zones</strong> to select them, then choose <strong>Merge</strong>.</li>
      <li><strong>Drag a line</strong> between zones to resize them.</li>
      <li><strong>Click a zone’s number</strong> to type its size or remove it.</li>
    </ul>
    <p className="zone-keys"><kbd className="kc xs">V</kbd> <kbd className="kc xs">H</kbd> split · <kbd className="kc xs">{macos ? "⌫" : "Backspace"}</kbd> remove · <kbd className="kc xs">{macos ? "⌘" : "Ctrl"}</kbd> <kbd className="kc xs">Z</kbd> undo</p>
  </div>;
  const frame = zoneFrame(zone, geometry);
  const adjacent = neighbours(zones, zone.id);
  const n = number(zone);
  return <div className="zone-selection">
    {panelHeader(`Zone ${n}`, `New windows fill it ${ordinal(n)}`)}
    <div className="zone-selection-field">
      <b>Size</b>
      <div className="zone-sizes" key={zone.id}>
        <SizeInput label="Width" size={frame.width} onCommit={(size) => onSize(zone, "x", size)} />
        <SizeInput label="Height" size={frame.height} onCommit={(size) => onSize(zone, "y", size)} />
      </div>
      {Math.min(frame.width, frame.height) < WARN_SIZE && <p className="zone-size-warning"><Icon name="warn" /> Some apps can’t get this small.</p>}
    </div>
    <div className="zone-selection-field">
      <b>Split</b>
      <div className="zone-split-buttons">
        <button type="button" className="btn" disabled={zone.width < 2 * MIN_ZONE} onClick={() => onSplit(zone, "x", 0.5)} title="V">Side by side</button>
        <button type="button" className="btn" disabled={zone.height < 2 * MIN_ZONE} onClick={() => onSplit(zone, "y", 0.5)} title="H">Top and bottom</button>
      </div>
    </div>
    {adjacent.length > 0 && <div className="zone-selection-field">
      <b>Merge with</b>
      <div className="zone-merge-buttons">{adjacent.map((other) => <button key={other.id} type="button" className="btn"
        onClick={() => onMerge([zone.id, other.id])}>Zone {number(other)}</button>)}</div>
    </div>}
    <div className="zone-selection-actions">
      {zones.length > 1 && <span>Fill order
        <button type="button" className="icon-btn" aria-label="Fill earlier" title="Fill earlier" disabled={n === 1} onClick={() => onOrder(zone.id, -1)}><Icon name="back" /></button>
        <button type="button" className="icon-btn" aria-label="Fill later" title="Fill later" disabled={n === zones.length} onClick={() => onOrder(zone.id, 1)}><Icon name="chev" /></button>
      </span>}
      <button type="button" className="btn ghost danger" title={macos ? "Delete" : "Backspace"} disabled={!adjacent.length} onClick={() => onRemove(zone.id)}><Icon name="trash" /> Remove</button>
    </div>
  </div>;
}
