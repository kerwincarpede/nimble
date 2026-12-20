import { useState } from "react";
import Dropdown from "../app/Dropdown";
import type { DisplaySet } from "./api";
import { displaySetName } from "./displaySets";

/**
 * The remembered set the connected displays make, on **Displays**: its name
 * with Rename and Forget, and the Bench to run when it connects.
 */
export default function DisplaySetLine({ set, benches, disabled, onChange }: {
  set: DisplaySet;
  benches: string[];
  disabled?: boolean;
  onChange: (change: { name?: string; bench?: string; forget?: boolean }) => void;
}) {
  const [renaming, setRenaming] = useState(false);
  const [draft, setDraft] = useState(set.name ?? "");
  const name = displaySetName(set);
  const rename = () => {
    setRenaming(false);
    if (draft.trim() !== (set.name ?? "")) onChange({ name: draft.trim() });
  };
  return (
    <section className="wp-set-line" aria-label="These displays">
      {renaming ? <form onSubmit={(event) => { event.preventDefault(); rename(); }}>
        <label>Name these displays <input value={draft} maxLength={80} autoFocus onChange={(event) => setDraft(event.target.value)} /></label>
        <button type="submit" className="btn sm">Save</button>
        <button type="button" className="btn sm" onClick={() => { setDraft(set.name ?? ""); setRenaming(false); }}>Cancel</button>
      </form> : <p>
        <strong>{name}</strong> <small>Nimble restores each Workspace's display and what each display showed when these displays connect.</small>
        <button type="button" className="btn sm" disabled={disabled} onClick={() => { setDraft(set.name ?? ""); setRenaming(true); }}>Rename</button>
        <button type="button" className="btn sm" disabled={disabled} onClick={() => onChange({ forget: true })}>Forget</button>
      </p>}
      <div className="wp-inline-field">
        <span>When these displays connect</span>
        <Dropdown label="When these displays connect" value={set.bench ?? ""} disabled={disabled}
          onChange={(bench) => onChange({ bench })}
          options={[
            { value: "", label: "Run nothing" },
            ...benches.map((bench) => ({ value: bench, label: `Run ${bench}` })),
            ...(set.bench && !benches.includes(set.bench) ? [{ value: set.bench, label: `Run ${set.bench}`, detail: "Not found" }] : []),
          ]} />
      </div>
    </section>
  );
}
