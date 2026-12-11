import { useContext, useId, useRef, useState } from "react";
import Dropdown, { type DropdownOption } from "../app/Dropdown";
import { Icon } from "../app/icons";
import type { Platform } from "../runtime/types";
import { LAYOUT_CHOICES } from "../live-workspaces/tiling";
import { plateStyle } from "../live-workspaces/presentation";
import type { Displays, Placement, PreferredDisplay, Profile, SavedLayout, WorkspaceLayoutChoice } from "./api";
import { DeskColors } from "./deskColors";
import { workspaceName, workspaceRef } from "../live-workspaces/keyBindings";
import { benchWorkspaceLayout, benchWorkspaces, displayLabel, displayPreference, preferredDisplays, realDisplayName, resolvePreferredDisplay, sameDisplayPreference, savedDisplayName } from "./layouts";

export function WorkspacePicker({ label, empty, names, value, onChange }: {
  label: string;
  empty: string;
  names: string[] | null;
  value?: string | null;
  onChange: (value: string | null) => void;
}) {
  const id = useId();
  const colours = useContext(DeskColors);
  const shown = value ? workspaceName(value) : value;
  const missing = shown && !names?.includes(shown) ? [shown] : [];
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <Dropdown id={id} value={shown ?? ""} onChange={(next) => onChange(next ? workspaceRef(next) : null)} options={[
        { value: "", label: empty },
        ...[...missing, ...(names ?? [])].map((name) => ({
          value: name, label: name, mark: colours[name] && <span className="dropdown-swatch" style={plateStyle(colours[name], 0)} />,
        })),
      ]} />
      {names === null && <p className="faint small">Workspace names are unavailable. Saved targets are kept.</p>}
      {shown && names && !names.includes(shown) && <p className="msg bad">Workspace “{shown}” is no longer configured.</p>}
    </div>
  );
}

const BENCH_LAYOUTS: (DropdownOption & { value: WorkspaceLayoutChoice })[] = [
  { value: "unchanged", label: "Leave as it is" },
  ...LAYOUT_CHOICES.map(({ value, title }) => ({
    value, label: title, mark: <span className={`ws-layout-preview ${value}`} aria-hidden="true"><i /><i /><i /></span>,
  })),
];

export function WorkspaceLayouts({ profile, platform, onChange }: { profile: Profile; platform: Platform; onChange: (name: string, layout: WorkspaceLayoutChoice) => void }) {
  const id = useId();
  const names = benchWorkspaces(profile, platform);
  return (
    <section aria-labelledby={id}>
      <h2 id={id}>Workspace layouts</h2>
      {names.map((name) => (
        <div className="bench-workspace-layout" key={name}>
          <span>{workspaceName(name)}</span>
          <Dropdown label={`${workspaceName(name)} layout`} value={benchWorkspaceLayout(profile, name)} onChange={(value) => {
            const layout = BENCH_LAYOUTS.find((choice) => choice.value === value)?.value;
            if (layout) onChange(name, layout);
          }} options={BENCH_LAYOUTS} />
        </div>
      ))}
      <p className="bench-help">{names.length ? "A layout applies when a run uses that Workspace and stays until you change it." : "Assign a window to a Workspace or choose a Landing Workspace to set its layout."}</p>
    </section>
  );
}

export function DisplayPreferences({ layout, displays, placement, onChange }: {
  layout: SavedLayout;
  displays: Displays | null;
  placement?: Placement;
  onChange: (preferences: PreferredDisplay[]) => void;
}) {
  const id = useId();
  const [entering, setEntering] = useState(false);
  const [returned, setReturned] = useState(false);
  const [draft, setDraft] = useState("");
  const live = displays?.platform === layout.platform ? displays.displays : [];
  const preferences = preferredDisplays(placement);
  const label = ({ name, id }: PreferredDisplay) => name ?? (id && (savedDisplayName(layout, id) || displayLabel(id, layout, live)));
  const candidates: PreferredDisplay[] = [];
  const addCandidate = (candidate: PreferredDisplay) => {
    const alreadyListed = preferences.some((other) => sameDisplayPreference(other, candidate)
      || (!other.id && !!other.name && resolvePreferredDisplay(other, live)?.id === candidate.id));
    if (!alreadyListed && !candidates.some((other) => sameDisplayPreference(other, candidate))) candidates.push(candidate);
  };
  live.forEach(({ id, name }) => addCandidate(displayPreference(id, name)));
  layout.displays.forEach((id) => addCandidate(displayPreference(id, savedDisplayName(layout, id) ?? live.find((display) => display.id === id)?.name)));
  const offlineName = realDisplayName(draft);
  const duplicate = offlineName ? preferences.find((other) => sameDisplayPreference(other, { name: offlineName })) : undefined;
  const canAdd = !!offlineName && !duplicate;
  const cancel = () => {
    setEntering(false);
    setReturned(true);
    setDraft("");
  };
  const addOffline = () => {
    if (!offlineName || duplicate) return;
    onChange([...preferences, { name: offlineName }]);
    cancel();
  };
  const occurrences = new Map<string, number>();
  const root = useRef<HTMLDivElement>(null);
  const focusRow = (row: number, ...actions: number[]) => requestAnimationFrame(() => {
    const buttons = [...root.current?.querySelectorAll(".display-preferences > li")[row]?.querySelectorAll<HTMLButtonElement>(".display-preference-actions button") ?? []];
    const target = actions.map((action) => buttons[action]).find((button) => button && !button.disabled);
    (target ?? root.current?.querySelector<HTMLElement>('[aria-label="Add preferred display"]'))?.focus({ preventScroll: true });
  });
  const move = (from: number, to: number) => {
    const next = [...preferences];
    [next[from], next[to]] = [next[to], next[from]];
    onChange(next);
    focusRow(to, to < from ? 0 : 1, to < from ? 1 : 0);
  };
  const removeAt = (row: number) => {
    onChange(preferences.filter((_, index) => index !== row));
    focusRow(Math.min(row, preferences.length - 2), 2);
  };
  return (
    <div ref={root} className="field" role="group" aria-labelledby={`${id}-label`}>
      <span id={`${id}-label`} className="label">Preferred displays</span>
      {preferences.length ? (
        <ol className="display-preferences">
          {preferences.map((preference, index) => {
            const name = label(preference);
            const entry = JSON.stringify([preference.name, preference.id]);
            const occurrence = occurrences.get(entry) ?? 0;
            occurrences.set(entry, occurrence + 1);
            return <li key={`${entry}-${occurrence}`}>
              <span title={preference.name && preference.id ? preference.id : undefined}>{name}</span>
              <div className="display-preference-actions">
                <button type="button" className="icon-btn" disabled={index === 0} title="Move up" aria-label={`Move ${name} up`} onClick={() => move(index, index - 1)}><Icon name="up" /></button>
                <button type="button" className="icon-btn" disabled={index === preferences.length - 1} title="Move down" aria-label={`Move ${name} down`} onClick={() => move(index, index + 1)}><Icon name="down" /></button>
                <button type="button" className="icon-btn" title="Remove preferred display" aria-label={`Remove ${name}`} onClick={() => removeAt(index)}><Icon name="x" /></button>
              </div>
            </li>;
          })}
        </ol>
      ) : <p className="bench-help">Wherever the app opens it</p>}
      {!entering ? (
        <Dropdown label="Add preferred display" value="" autoFocus={returned} options={[
          { value: "", label: "Add preferred display…" },
          ...candidates.map((candidate, index) => ({
            value: String(index), label: label(candidate) ?? "",
            detail: candidates.some((other) => other !== candidate && label(other) === label(candidate)) ? candidate.id : undefined,
          })),
          { value: "name", label: "Enter a display name…" },
        ]} onChange={(value) => {
          if (value === "name") setEntering(true);
          else onChange([...preferences, candidates[Number(value)]]);
        }} />
      ) : (
        <div className="field">
          <label htmlFor={id}>Display name</label>
          <input id={id} type="text" autoComplete="off" autoFocus value={draft} aria-invalid={!!duplicate}
            aria-describedby={duplicate ? `${id}-duplicate` : undefined} onChange={(event) => setDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                addOffline();
              }
              if (event.key === "Escape") {
                event.stopPropagation();
                cancel();
              }
            }} />
          {duplicate && <p className="msg bad" id={`${id}-duplicate`}>{label(duplicate)} is already a preferred display.</p>}
          <div className="row">
            <button type="button" className="btn sm" disabled={!canAdd} onClick={addOffline}>Add</button>
            <button type="button" className="btn sm ghost" onClick={cancel}>Cancel</button>
          </div>
        </div>
      )}
    </div>
  );
}

export function PlacementDestination({ placement, layout, displays, names, onChange, onRemove }: {
  placement: Placement;
  layout: SavedLayout;
  displays: Displays | null;
  names: string[] | null;
  onChange: (patch: Partial<Placement>) => void;
  onRemove: () => void;
}) {
  return (
    <div className="destination-fields">
      <WorkspacePicker label="Workspace" empty="No Workspace" names={names} value={placement.desk} onChange={(desk) => onChange({ desk })} />
      <DisplayPreferences layout={layout} displays={displays} placement={placement}
        onChange={(preferredDisplays) => preferredDisplays.length ? onChange({ preferredDisplays }) : onRemove()} />
    </div>
  );
}
