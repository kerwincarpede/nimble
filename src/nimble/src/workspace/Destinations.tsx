import { useContext, useId } from "react";
import Dropdown from "../app/Dropdown";
import { plateStyle } from "../live-workspaces/presentation";
import type { Displays, Placement, SavedLayout } from "./api";
import { DeskColors } from "./deskColors";
import { displayLabel } from "./layouts";

export function WorkspacePicker({ label, empty, names, value, onChange }: {
  label: string;
  empty: string;
  names: string[] | null;
  value?: string | null;
  onChange: (value: string | null) => void;
}) {
  const id = useId();
  const colours = useContext(DeskColors);
  const missing = value && !names?.includes(value) ? [value] : [];
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <Dropdown id={id} value={value ?? ""} onChange={(next) => onChange(next || null)} options={[
        { value: "", label: empty },
        ...[...missing, ...(names ?? [])].map((name) => ({
          value: name, label: name, mark: colours[name] && <span className="dropdown-swatch" style={plateStyle(colours[name], 0)} />,
        })),
      ]} />
      {names === null && <p className="faint small">Workspace names are unavailable. Saved targets are kept.</p>}
      {value && names && !names.includes(value) && <p className="msg bad">Workspace “{value}” is no longer configured.</p>}
    </div>
  );
}

export function DisplayPicker({ layout, displays, value, empty, label = "Display", onChange }: {
  layout: SavedLayout;
  displays: Displays | null;
  value: string | null;
  empty?: string;
  label?: string;
  onChange: (displayId: string | null) => void;
}) {
  const id = useId();
  const live = displays?.platform === layout.platform ? displays.displays : [];
  const connected = (displayId: string) => displays?.platform !== layout.platform || live.some((display) => display.id === displayId);
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <Dropdown id={id} value={value ?? ""} onChange={(next) => onChange(next || null)} disabled={!layout.displays.length} options={[
        ...(empty ? [{ value: "", label: empty }] : []),
        ...layout.displays.map((displayId) => ({ value: displayId, label: displayLabel(displayId, layout, live), detail: connected(displayId) ? undefined : "Not connected" })),
      ]} />
      {value && !connected(value) && <p className="msg bad">Display “{displayLabel(value, layout, live)}” is disconnected.</p>}
    </div>
  );
}

export function PlacementDestination({ placement, layout, displays, names, onChange }: {
  placement: Placement;
  layout: SavedLayout;
  displays: Displays | null;
  names: string[] | null;
  onChange: (patch: Partial<Placement>) => void;
}) {
  return (
    <div className="destination-fields">
      <WorkspacePicker label="Workspace" empty="No Workspace" names={names} value={placement.desk} onChange={(desk) => onChange({ desk })} />
      <DisplayPicker layout={layout} displays={displays} value={placement.displayId} onChange={(displayId) => { if (displayId) onChange({ displayId }); }} />
    </div>
  );
}
