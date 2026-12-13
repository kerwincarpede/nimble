import { useId } from "react";
import Dropdown from "../../app/Dropdown";
import { Icon } from "../../app/icons";
import type { TilingSettings } from "../tiling";
import type { ZoneLayout } from "./presets";
import ZoneThumbnail from "./ZoneThumbnail";

export type DragKeys = Pick<TilingSettings, "zoneDragModifier" | "desktopZoneDragModifier">;

const MAC_MODIFIERS = [{ value: "command", label: "Command" }, { value: "shift", label: "Shift" }, { value: "control", label: "Control" }, { value: "off", label: "Off" }] as const;
const DESKTOP_MODIFIERS = [{ value: "control", label: "Ctrl" }, { value: "shift", label: "Shift" }, { value: "off", label: "Off" }] as const;
const SAVED_ALT = { value: "alt", label: "Alt" } as const;

export function SavedLayouts({ layouts, current, removed, usages, onUse, onRemove, onRestore }: {
  layouts: ZoneLayout[];
  current: string;
  removed: string[];
  usages: (id: string) => string[];
  onUse: (id: string) => void;
  onRemove: (layout: ZoneLayout) => void;
  onRestore: (id: string) => void;
}) {
  const usageId = useId();
  if (!layouts.length) return null;
  return <section className="zone-saved" aria-labelledby={`${usageId}-title`}>
    <h3 id={`${usageId}-title`}>Your layouts</h3>
    <ul>{layouts.map((layout) => {
      const gone = removed.includes(layout.id);
      const here = layout.id === current;
      const levels = usages(layout.id);
      const note = gone ? "Deleted when you apply" : here ? "Shown here" : levels.length ? `In use by ${levels.join(", ")}` : "Unused";
      return <li key={layout.id} className={gone ? "gone" : here ? "here" : undefined}>
        <ZoneThumbnail zones={layout.zones} />
        <div><strong>{layout.name}</strong><small id={`${usageId}-${layout.id}`}>{note}</small></div>
        {gone
          ? <button type="button" className="btn sm" aria-label={`Keep ${layout.name}`} onClick={() => onRestore(layout.id)}>Keep</button>
          : <>
            <button type="button" className="btn sm" aria-label={`Use ${layout.name} here`} disabled={here} onClick={() => onUse(layout.id)}>Use</button>
            <button type="button" className="icon-btn" aria-label={`Delete ${layout.name}`} aria-describedby={`${usageId}-${layout.id}`}
              title={levels.length || here ? undefined : "Delete"} disabled={levels.length > 0 || here} onClick={() => onRemove(layout)}><Icon name="trash" /></button>
          </>}
      </li>;
    })}</ul>
  </section>;
}

export function DragKey({ keys, macos, onChange }: { keys: DragKeys; macos: boolean; onChange: (keys: DragKeys) => void }) {
  const desktopModifiers = keys.desktopZoneDragModifier === "alt" ? [...DESKTOP_MODIFIERS, SAVED_ALT] : DESKTOP_MODIFIERS;
  const options = macos ? MAC_MODIFIERS : desktopModifiers;
  return <section className="zone-drag-key">
    <h3 aria-hidden="true">Hold while dragging</h3>
    <Dropdown label="Hold while dragging" className="sm" options={[...options]}
      value={macos ? keys.zoneDragModifier ?? "command" : keys.desktopZoneDragModifier ?? "control"}
      onChange={(value) => {
        if (macos) {
          const modifier = MAC_MODIFIERS.find((option) => option.value === value)?.value;
          if (modifier) onChange({ ...keys, zoneDragModifier: modifier });
        } else {
          const modifier = desktopModifiers.find((option) => option.value === value)?.value;
          if (modifier) onChange({ ...keys, desktopZoneDragModifier: modifier });
        }
      }} />
    <small>Drop a window on a highlighted zone to place it there.{macos ? "" : " Windows and Linux share this key; your Mac keeps its own."}</small>
  </section>;
}
