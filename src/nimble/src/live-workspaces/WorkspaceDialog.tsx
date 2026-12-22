import { useEffect, useId, useRef, useState } from "react";
import Dialog from "../app/Dialog";
import Dropdown from "../app/Dropdown";
import { Icon } from "../app/icons";
import { keyLabel } from "../app/keys";
import type { NamedWorkspace, WorkspaceEdit, WorkspaceSnapshot } from "./api";
import { useHost } from "../app/platform";
import { displayPreference } from "./presentation";
import { DIGITS, freeDigits, keyBlocker, type KeyModifiers } from "./keyBindings";
import { labelProblem, validLabel } from "./labels";
import { ColourPicker, DisplayPicker, LabelField, WorkspaceLinks } from "./WorkspaceDetail";

export type WorkspaceDialogue = { kind: "create" } | { kind: "rename" | "remove"; row: NamedWorkspace };

const SUGGESTIONS = ["Code", "Web", "Chat", "Mail", "Design", "Docs", "Notes", "Music"];

const STEPS = ["Name", "Display and place", "Keys"] as const;
const FIRST_FIELD = 'input:not([type="radio"]):not([type="checkbox"]), input[type="radio"]:checked, select, button.kc:not([disabled])';

export default function WorkspaceDialog({ dialogue, snapshot, saving, error, onSave, onClose, onReload, onRecover, onKeys, modifiers }: {
  dialogue: WorkspaceDialogue;
  snapshot: WorkspaceSnapshot;
  saving: boolean;
  error: string | null;
  onSave: (edit: WorkspaceEdit) => void;
  onClose: () => void;
  onReload: () => void;
  onRecover: () => void;
  /** Gives a newly created Workspace its switch and send keys. */
  onKeys?: (name: string, key: string) => void;
  modifiers?: KeyModifiers;
}) {
  const { kind } = dialogue;
  const { platform } = useHost();
  const keysShown = (platform === "macos" || !!snapshot.status.capabilities?.automation) && !!onKeys;
  const { go, send } = modifiers ?? { go: "Alt", send: "Alt+Shift" };
  const [labelText, setLabelText] = useState("");
  const label = validLabel(labelText);
  const labelError = labelProblem(labelText, snapshot.workspaces);
  const free = freeDigits(snapshot.tiling, snapshot.leaderKeys, platform, undefined, modifiers);
  const blocker = label && !labelError ? keyBlocker(snapshot.tiling, snapshot.leaderKeys, platform, "\u0000new", label, modifiers) : null;
  const labelKey = label && !labelError && !blocker ? label : null;
  const [picked, setDigit] = useState<string | null | undefined>();
  const nextFree = free.find((value) => !snapshot.workspaces.some((other) => other.label === value)) ?? free[0] ?? null;
  const digit = picked === undefined ? labelKey ?? nextFree : picked;
  const keyChoices = labelKey && !DIGITS.includes(labelKey) ? [labelKey, ...DIGITS] : DIGITS;
  const open = (value: string) => value === labelKey || free.includes(value);
  const [step, setStep] = useState<number | null>(null);
  const row = "row" in dialogue ? dialogue.row : undefined;
  const names = snapshot.workspaces.map((workspace) => workspace.name);
  const index = row ? names.indexOf(row.name) : -1;
  const [name, setName] = useState(row?.name ?? "");
  const [color, setColor] = useState<string | null>(null);
  const [display, setDisplay] = useState("");
  const [position, setPosition] = useState(names.length);
  const [target, setTarget] = useState(names[index > 0 ? index - 1 : 1] ?? "");
  const [confirm, setConfirm] = useState(false);
  const formId = useId();
  const nameErrorId = useId();
  const primaryButton = useRef<HTMLButtonElement>(null);
  const form = useRef<HTMLFormElement>(null);
  const stepped = useRef(false);
  useEffect(() => {
    if (confirm) primaryButton.current?.focus();
    else if (stepped.current) form.current?.querySelector<HTMLElement>(FIRST_FIELD)?.focus();
  }, [confirm]);
  useEffect(() => {
    if (!stepped.current) return;
    form.current?.querySelector<HTMLElement>(FIRST_FIELD)?.focus();
  }, [step]);
  const goTo = (next: number | null) => {
    stepped.current = true;
    setStep(next);
  };
  const trimmed = name.trim();
  const duplicate = names.find((other) => other !== row?.name && other.trim().toLowerCase() === trimmed.toLowerCase());
  const nameError = duplicate ? `${duplicate} already uses that name. Names ignore case.`
    : /\p{Cc}/u.test(trimmed) ? "Remove control characters from the name." : null;
  const allowed = !saving && (kind === "remove" || (!!trimmed && !nameError && !labelError && trimmed !== row?.name));
  const state = snapshot.status.workspaces?.find((workspace) => workspace.name === row?.name);
  const stale = error?.includes("Reload") || error?.includes("changed");
  const title = kind === "create" ? "New Workspace" : kind === "rename" ? "Rename Workspace" : "Remove Workspace";
  const lastStep = keysShown ? STEPS.length - 1 : STEPS.length - 2;
  const stepping = kind === "create" && step !== null && step < lastStep;
  const primary = kind === "create" ? (stepping ? "Next" : "Create") : kind === "rename" ? (confirm ? "Rename" : "Continue") : `Remove ${row?.name}`;
  return (
    <Dialog title={title} className="ws-dialogue" onClose={() => { if (!saving) onClose(); }} scrimCloses={!saving}
      footer={<>
        <button type="button" className="btn ghost" disabled={saving} onClick={onClose}>Cancel</button>
        {kind === "create" && step === null && <button type="button" className="btn" disabled={saving} onClick={() => goTo(0)}>Step by step…</button>}
        {kind === "create" && step === 0 && <button type="button" className="btn" disabled={saving} onClick={() => goTo(null)}>All on one page</button>}
        {kind === "create" && step !== null && step > 0 && <button type="button" className="btn" disabled={saving} onClick={() => goTo(step - 1)}>Back</button>}
        {kind === "rename" && confirm && <button type="button" className="btn" disabled={saving} onClick={() => { stepped.current = true; setConfirm(false); }}>Back</button>}
        <button ref={primaryButton} type="submit" form={formId} className={`btn ${kind === "remove" ? "danger" : "ink"}`} disabled={!allowed || stale}>{saving ? "Saving…" : primary}</button>
      </>}>
      <form ref={form} id={formId} className="dlg-body ws-form" onKeyDown={(event) => {
        if (event.key !== "Enter" || event.nativeEvent.isComposing || !(event.target instanceof HTMLInputElement) || event.target.type !== "text") return;
        event.preventDefault();
        primaryButton.current?.click();
      }} onSubmit={(event) => {
        event.preventDefault();
        if (!allowed || stale) return;
        if (kind === "create" && stepping) goTo((step ?? 0) + 1);
        else if (kind === "create") {
          onSave({ kind, name: trimmed, ...(label && { label }), color, displays: display ? [display] : [], position });
          if (keysShown && digit) onKeys?.(trimmed, digit);
        }
        if (kind === "rename" && row) {
          if (confirm) onSave({ kind, name: row.name, target: trimmed });
          else setConfirm(true);
        }
        if (kind === "remove" && row) onSave({ kind, name: row.name, target: target || null });
      }}>
        {kind === "create" && step !== null && <p className="ws-muted" aria-live="polite">Step {step + 1} of {lastStep + 1} · {STEPS[step]}</p>}
        {kind !== "remove" && !confirm && (step === null || step === 0) && (
          <label className="ws-field">
            <span>Name</span>
            <input value={name} data-autofocus onChange={(event) => setName(event.currentTarget.value)}
              aria-invalid={!!nameError} aria-describedby={nameError ? nameErrorId : undefined} disabled={saving} />
            {nameError && <span id={nameErrorId} role="alert">{nameError}</span>}
          </label>
        )}
        {kind === "create" && (step === null || step === 0) && <LabelField value={labelText} problem={labelError} disabled={saving} onChange={(value) => {
          setLabelText(value);
          setDigit((current) => current === null ? null : undefined);
        }} />}
        {kind === "create" && !trimmed && (step === null || step === 0) && <div className="ws-suggest" role="group" aria-label="Suggested names">
          {SUGGESTIONS.filter((suggestion) => !names.some((taken) => taken.toLowerCase() === suggestion.toLowerCase())).slice(0, 4).map((suggestion) => (
            <button key={suggestion} type="button" className="btn sm ghost" disabled={saving} onClick={() => setName(suggestion)}>{suggestion}</button>
          ))}
        </div>}
        {kind === "create" && (step === null || step === 0) && <ColourPicker color={color} onChange={setColor} disabled={saving} />}
        {kind === "create" && step === null && <DisplayPicker label="Display" value={display} displays={snapshot.status.displays} automatic="Main display" onChange={setDisplay} disabled={saving} />}
        {kind === "create" && step === 1 && <fieldset className="ws-display-cards" disabled={saving}>
          <legend>Display</legend>
          {[{ id: "", name: "Main display", hint: "Follows whichever display is main" }, ...snapshot.status.displays.map((screen) => ({
            id: displayPreference(screen, snapshot.status.displays), name: screen.name, hint: `${screen.workArea.width} × ${screen.workArea.height}${screen.primary ? " · Main" : ""}`,
          }))].map((card) => (
            <label key={card.id || "main"} className="ws-display-card">
              <input type="radio" name="ws-new-display" checked={display === card.id} onChange={() => setDisplay(card.id)} />
              <strong>{card.name}</strong><small>{card.hint}</small>
            </label>
          ))}
        </fieldset>}
        {kind === "create" && keysShown && (step === null || step === 2) && <fieldset className="ws-key-digits" disabled={saving}>
          <legend>Keys</legend>
          <div className="ws-digits">
            {keyChoices.map((value) => (
              <button key={value} type="button" className="kc" aria-pressed={digit === value} disabled={!open(value)} title={open(value) ? undefined : "In use"}
                aria-label={open(value) ? value : `${value}, in use`} onClick={() => setDigit(value)}>{value}</button>
            ))}
          </div>
          {blocker && <p>{keyLabel(blocker.chord, platform)} {blocker.does}.{digit ? ` Use ${keyLabel(`${go}+${digit}`, platform)} instead, or choose another number.` : ""}</p>}
          <p className="ws-muted">{digit ? `${keyLabel(`${go}+${digit}`, platform)} switches to it; ${keyLabel(`${send}+${digit}`, platform)} sends the front window there.` : "No keys for now. Add them later in Keys."}</p>
          <label><input type="checkbox" checked={!digit} onChange={(event) => setDigit(event.currentTarget.checked ? null : undefined)} /> No keys for now</label>
        </fieldset>}
        {kind === "create" && (step === null || step === 1) && <>
          {names.length > 0 && <div className="ws-field"><span>Place it</span>
            <Dropdown label="Place it" value={String(position)} disabled={saving} onChange={(value) => setPosition(Number(value))}
              options={[
                { value: String(names.length), label: "At the end" },
                { value: "0", label: "At the start" },
                ...names.slice(0, -1).map((name, index) => ({ value: String(index + 1), label: `After ${name}` })),
              ]} />
          </div>}
        </>}
        {kind === "rename" && confirm && row && <>
          <h3>{row.name} → {trimmed}</h3>
          <p>Workspace links, its display and window history move to the new name together.</p>
          <WorkspaceLinks row={row} state={state} includeActionCount />
          {row.commands.length > 0 && <div className="notice warn">
            <Icon name="warn" />
            <div>
              <strong>Commands that mention {row.name}</strong>
              <ul className="ws-links">{row.commands.map((command) => <li key={command}>{command}</li>)}</ul>
              <p>Review these commands by hand after renaming.</p>
            </div>
          </div>}
        </>}
        {kind === "remove" && row && <>
          <h3>Remove {row.name}?</h3>
          {names.length > 1 ? <div className="ws-field"><span>Move its windows and Bench targets to</span>
            <Dropdown label="Move its windows and Bench targets to" value={target} autoFocus disabled={saving} onChange={setTarget}
              options={names.filter((name) => name !== row.name).map((name) => ({ value: name, label: name }))} />
          </div> : <p>Windows stay on their displays. With management on, each display tiles as one group.</p>}
          <ol className="ws-links">
            <li>{saving ? "Recovering parked windows before removal…" : "Parked windows come back first."}</li>
            <li>{target ? `Windows and Bench targets move to ${target}.` : "Bench targets are cleared."} Its keys and display are removed.</li>
          </ol>
          <WorkspaceLinks row={row} state={state} includeActionCount />
        </>}
        {error && <div className="notice bad" role="alert">
          <Icon name="warn" />
          <div>
            {error}{" "}
            {stale && <button type="button" className="btn" onClick={onReload}>Reload</button>}
            {!stale && kind === "remove" && snapshot.status.ownership !== "unsupported"
              && <button type="button" className="btn" onClick={onRecover} disabled={saving}>Bring all windows back</button>}
          </div>
        </div>}
      </form>
    </Dialog>
  );
}
