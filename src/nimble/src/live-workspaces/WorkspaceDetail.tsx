import { useId, useState, type ReactNode } from "react";
import { Icon } from "../app/icons";
import { keyLabel } from "../app/keys";
import { DIGITS, describe, type KeyModifiers } from "./keyBindings";
import { keyCapText, modifierCaps } from "./keyStyles";
import { labelProblem, validLabel, workspaceLabels } from "./labels";
import Dropdown from "../app/Dropdown";
import Menu from "../app/Menu";
import { useHost } from "../app/platform";
import type { Platform } from "../runtime/types";
import type { KnownDisplay, ManagementStatus, NamedWorkspace, WorkspaceEdit, WorkspaceLayout, WorkspaceState } from "./api";
import LayoutTrail, { type TrailStep } from "./LayoutTrail";
import { layoutTitle, type resolveZones } from "./zones/settings";
import { ForgetDialog } from "./AwayDisplay";
import LayoutPicker from "./LayoutPicker";
import { LAYOUT_CHOICES } from "./tiling";
import type { NotConnected } from "./map/remembered";
import { plural, TITLE_ID, type Page } from "./page";
import { Card, ScopeTag } from "./PageParts";
import { displayPreference, displayState, hidesWhenAway, plateStyle, preferredName, PLATES, type Displays } from "./presentation";
import { isPortrait } from "./zones/geometry";
import ZoneThumbnail from "./zones/ZoneThumbnail";
import PreferredDisplays from "./PreferredDisplays";
import WorkspaceActions, { type SaveEdit } from "./WorkspaceActions";

export function ColourPicker({ color, onChange, disabled, index }: {
  color: string | null;
  onChange: (color: string | null) => void;
  disabled?: boolean;
  index?: number;
}) {
  const custom = color && !PLATES.some(([, value]) => value === color.toLowerCase());
  const auto = index === undefined ? null : { name: PLATES[index % PLATES.length][0], style: plateStyle(null, index) };
  return (
    <fieldset className="ws-colours" disabled={disabled}>
      <legend>Colour</legend>
      <button type="button" className="ws-plate auto" aria-label="Auto" aria-pressed={color === null} onClick={() => onChange(null)}
        title={auto ? `Auto: ${auto.name}` : undefined} style={auto ? { boxShadow: `inset 0 -5px 0 ${String(auto.style.background)}` } : undefined}>A</button>
      {PLATES.map(([name, value], index) => (
        <button key={name} type="button" className="ws-plate" style={plateStyle(value, index)} aria-label={name} aria-pressed={color?.toLowerCase() === value} onClick={() => onChange(value)} />
      ))}
      {custom && <span className="ws-custom"><span className="ws-plate" style={plateStyle(color, 0)} />{color}</span>}
      {auto && color === null && <small className="ws-muted ws-auto-note">Auto picks {auto.name} from its place in the list.</small>}
    </fieldset>
  );
}

export function DisplayPicker({ label, value, displays, automatic, onChange, disabled }: {
  label: string;
  value: string;
  displays: Displays;
  automatic: string;
  onChange: (display: string) => void;
  disabled?: boolean;
}) {
  return (
    <div className="ws-field">
      <span>{label}</span>
      <Dropdown label={label} value={value} disabled={disabled} onChange={onChange} options={[
        { value: "", label: automatic },
        ...displays.map((display) => ({ value: displayPreference(display, displays), label: display.name, detail: display.primary ? "Main" : undefined })),
      ]} />
    </div>
  );
}

function keyMeaning(key: NamedWorkspace["keys"][number]): string {
  const meaning = describe(key.command);
  return `${meaning[0].toUpperCase()}${meaning.slice(1)}${key.scope === "service" ? " in service mode" : ""}`;
}

function linkedKeyLabel({ chord, scope }: NamedWorkspace["keys"][number], platform: Platform): string {
  if (scope !== "gesture") return keyLabel(chord, platform);
  const parts = chord.split("+");
  const main = parts.pop() ?? "";
  return [...modifierCaps(parts.join("+"), platform), keyCapText(main, platform)].join(platform === "macos" ? " " : "+");
}

export function WorkspaceLinks({ row, state, includeActionCount = false }: { row: NamedWorkspace; state?: WorkspaceState; includeActionCount?: boolean }) {
  const { platform } = useHost();
  const actionsCount = row.enter.length + row.leave.length;
  return (
    <ul className="ws-links">
      {row.keys.map((key) => <li key={`${key.scope} ${key.chord}`}><kbd className="kc xs">{linkedKeyLabel(key, platform)}</kbd> {keyMeaning(key)}</li>)}
      {row.benches.map((bench, index) => <li key={index}>Bench <strong>{bench.name}</strong>{bench.landing ? " · Lands here" : ""}{bench.placements ? ` · ${plural(bench.placements, "placement")}` : ""}</li>)}
      {includeActionCount && actionsCount > 0 && <li>{actionsCount} {actionsCount === 1 ? "Workspace action" : "Workspace actions"}</li>}
      {!!state?.members && <li>{state.members} {state.members === 1 ? "window" : "windows"}{state.parked > 0 ? ` · ${state.parked} parked` : ""}</li>}
    </ul>
  );
}

export function LabelField({ value, automatic, problem, disabled, onChange, onLeave }: {
  value: string;
  automatic?: string;
  problem: string | null;
  disabled?: boolean;
  onChange: (label: string) => void;
  onLeave?: () => void;
}) {
  const id = useId();
  return (
    <div className="ws-field ws-label">
      <label htmlFor={id}>Label</label>
      <input id={id} value={value} placeholder={automatic} autoComplete="off" spellCheck={false} disabled={disabled} aria-invalid={!!problem} aria-describedby={`${id}-hint`}
        onChange={(event) => onChange(event.currentTarget.value)} onBlur={onLeave}
        onKeyDown={(event) => { if (event.key === "Enter" && onLeave) onLeave(); }} />
      <span id={`${id}-hint`}>{problem ? <span role="alert">{problem}</span> : <small className="ws-muted">One letter or digit, shown on the bar.</small>}</span>
    </div>
  );
}

function WorkspaceLabel({ row, rows, disabled, onSave }: {
  row: NamedWorkspace;
  rows: NamedWorkspace[];
  disabled: boolean;
  onSave: (label: string | null) => void;
}) {
  const saved = row.label ?? "";
  const [from, setFrom] = useState(saved);
  const [draft, setDraft] = useState(saved);
  const [sent, setSent] = useState<string | null>(null);
  if (from !== saved) {
    setFrom(saved);
    if (draft === from || validLabel(draft) === validLabel(saved) || draft === sent) setDraft(saved);
  }
  const problem = labelProblem(draft, rows, row.name);
  return <LabelField value={draft} automatic={workspaceLabels(rows.map((other) => other.name === row.name ? { name: other.name } : other))[rows.indexOf(row)]}
    problem={problem} disabled={disabled} onChange={setDraft}
    onLeave={() => {
      const label = validLabel(draft);
      if (problem || label === (row.label ?? null)) return;
      setSent(draft);
      onSave(label);
    }} />;
}

export interface DigitChoice {
  value: string | null;
  free: string[];
  modifiers: KeyModifiers;
  label: { key: string; set: boolean; blocker: { chord: string; does: string } | null } | null;
  onChange: (key: string | null) => void;
}

function KeyOffer({ name, choice, disabled }: { name: string; choice: DigitChoice; disabled: boolean }) {
  const { platform } = useHost();
  const { label, value, free, modifiers, onChange } = choice;
  if (!label || label.set) return null;
  const caps = (key: string) => [keyLabel(`${modifiers.go}+${key}`, platform), keyLabel(`${modifiers.send}+${key}`, platform)];
  const { blocker } = label;
  const next = blocker ? free[0] : label.key;
  const keeps = blocker && value !== null && /^\d$/.test(value);
  return (
    <div className="notice info" role="note">
      <Icon name="info" />
      <div>{blocker && <>{keyLabel(blocker.chord, platform)} {blocker.does}. </>}
        {keeps ? <>{name} keeps {caps(value)[0]}.</>
          : next ? <>{caps(next)[0]} can switch to {name}, and {caps(next)[1]} can send a window there.
            <div className="wp-fixes"><button type="button" className="btn sm" disabled={disabled} onClick={() => onChange(next)}>Use {caps(next).join(" and ")}</button></div></>
            : "No number key is free. Choose keys in Keys."}
      </div>
    </div>
  );
}

export function WorkspaceHead({ row, plate, index, total, status, saveStatus, blocked, edit, rename, remove, switchTo }: {
  row: NamedWorkspace;
  plate: string;
  index: number;
  total: number;
  status: ManagementStatus;
  saveStatus: ReactNode;
  blocked?: string;
  edit: (edit: WorkspaceEdit) => void;
  rename: () => void;
  remove: () => void;
  switchTo: () => void;
}) {
  const { state, fallback, hidden, label } = displayState(row, status);
  const reasonId = useId();
  const disabled = !!blocked;
  let reason = blocked;
  if (state?.focused) reason = `${row.name} is already focused.`;
  else if (hidden) reason = `${row.name} needs ${preferredName(row, status)}.`;
  else if (status.paused) reason = "Resume window management to switch.";
  else if (status.workspaceMode === "recoveryPending") reason = "Bring your windows back before switching.";
  const facts = [
    ...hidden ? ["Not connected"] : [fallback ? "Waiting" : state?.focused ? "Focused" : state?.active && "Showing",
    fallback ? `on ${label}` : label,
    state && plural(state.members, "window")],
    total > 1 && `Workspace ${index + 1} of ${total}`,
  ].filter(Boolean).join(" · ");
  return (
    <header className="wp-head wp-ws-head">
      <span className="ws-plate large" style={plateStyle(row.color, index)} aria-hidden="true">{plate}</span>
      <div className="wp-title">
        <h1 id={TITLE_ID} tabIndex={-1} aria-label={row.name}><button type="button" className="ws-title-button" aria-label={`Rename ${row.name}`} title="Rename" disabled={disabled} onClick={rename}>{row.name}</button></h1>
        <ScopeTag plate={plateStyle(row.color, index)}>Only {row.name}</ScopeTag>
        <p className={`wp-sub${fallback ? " ws-warn" : ""}`}>{state?.focused && !fallback && <i className="nv-live" />}{facts}</p>
      </div>
      <div className="wp-head-tools">
        {saveStatus}
        {status.ownership === "manager" && <span className="ws-action">
          {reason && <small className="ws-muted" id={reasonId}>{reason}</small>}
          <button type="button" className="btn" disabled={!!reason} aria-describedby={reason ? reasonId : undefined} onClick={switchTo}>Switch to</button>
        </span>}
        <Menu label={`More actions for ${row.name}`} align="end" items={[
          { label: "Rename…", disabled, onSelect: rename },
          { label: "Move up", disabled: disabled || index === 0, onSelect: () => edit({ kind: "reorder", name: row.name, position: index - 1 }) },
          { label: "Move down", disabled: disabled || index === total - 1, onSelect: () => edit({ kind: "reorder", name: row.name, position: index + 1 }) },
          { label: "Remove…", disabled, danger: true, separatorBefore: true, onSelect: remove },
        ]}>More <Icon name="down" /></Menu>
      </div>
    </header>
  );
}

function WaitingNotice({ row, hidden, label, away, disabled, onPreferHere, onForget }: {
  row: NamedWorkspace;
  hidden: boolean;
  label: string;
  away: NotConnected | undefined;
  disabled: boolean;
  onPreferHere: () => void;
  onForget?: (display: NotConnected) => void;
}) {
  const [asking, setAsking] = useState(false);
  return (
    <div className="notice warn wp-problem" role="note">
      <Icon name="warn" />
      <div><strong>{row.displays.length > 1 ? "No preferred display is connected." : `${away?.name ?? row.displays[0]} isn’t connected.`}</strong> {hidden ? `${row.name} is hidden until ${row.displays.length > 1 ? "one" : "it"} connects.`
        : `${row.name} shows on ${label} for now${hidesWhenAway(row) ? ", and hides once it’s empty and you’ve left it" : ""}.`}
        <div className="wp-fixes">
          <button type="button" className="btn sm" disabled={disabled} onClick={onPreferHere}>Also prefer {label}</button>
          {away && onForget && <button type="button" className="btn sm ghost" disabled={disabled} onClick={() => setAsking(true)}>Forget {away.name}…</button>}
        </div>
      </div>
      {asking && away && onForget && <ForgetDialog display={away} onForget={() => onForget(away)} onClose={() => setAsking(false)} />}
    </div>
  );
}

export function WorkspaceCards({ row, rows, index, status, benches, disabled, trail, zoneResolution, displayLayout, keyDigit, away, known, edit, onPreferHere, onForget, onOpen, openZones, removeAction }: {
  row: NamedWorkspace;
  rows: NamedWorkspace[];
  index: number;
  status: ManagementStatus;
  benches: string[];
  disabled: boolean;
  trail: TrailStep[];
  zoneResolution: ReturnType<typeof resolveZones>;
  displayLayout: WorkspaceLayout;
  keyDigit?: DigitChoice;
  away?: NotConnected;
  known: KnownDisplay[];
  edit: SaveEdit;
  onPreferHere: () => void;
  onForget?: (display: NotConnected) => void;
  onOpen: (page: Page) => void;
  openZones: (scope: "workspace" | "display") => void;
  removeAction: (edit: Extract<WorkspaceEdit, { kind: "removeAction" }>) => void;
}) {
  const { platform } = useHost();
  const { fallback, hidden, label, display } = displayState(row, status);
  const own = display ? row.displayLayouts?.[display.id] : undefined;
  const { zones, zoneSource } = zoneResolution;
  const zonesFrom = zoneSource?.workspace ? (zoneSource.display ? `Own zones on ${label}` : `${row.name}’s own zones`)
    : zoneSource?.display ? `Zones from ${label}` : "Default zones";
  const digitLabel = (digit: string) => ({
    value: digit, label: `${keyLabel(`${keyDigit?.modifiers.go}+${digit}`, platform)} switches`, detail: `${keyLabel(`${keyDigit?.modifiers.send}+${digit}`, platform)} sends the window`,
  });
  const letters = new Set([keyDigit?.value, keyDigit?.label?.blocker ? null : keyDigit?.label?.key].filter((key): key is string => !!key && !DIGITS.includes(key)));
  return (
    <>
      <div className="wp-deck even">
        <Card id="ws-workspace-details" title="Display, colour and keys">
          <WorkspaceLabel row={row} rows={rows} disabled={disabled} onSave={(label) => edit({ kind: "label", name: row.name, label })} />
          <PreferredDisplays value={row.displays} displays={status.displays} known={known} disabled={disabled} onlyWhenConnected={!!row.onlyWhenConnected}
            onOnlyWhenConnected={(on) => edit({ kind: "onlyWhenConnected", name: row.name, on })}
            onChange={(displays) => edit({ kind: "displays", name: row.name, displays })} />
          {(fallback || hidden) && <WaitingNotice row={row} hidden={hidden} label={label} away={away} disabled={disabled} onPreferHere={onPreferHere} onForget={onForget} />}
          <ColourPicker color={row.color} index={index} disabled={disabled} onChange={(color) => edit({ kind: "color", name: row.name, color })} />
          {keyDigit && <div className="ws-field"><span>Keys</span>
            <Dropdown label="Keys" value={keyDigit.value ?? ""} disabled={disabled} onChange={(digit) => keyDigit.onChange(digit || null)}
              options={[
                { value: "", label: "No number keys" },
                ...[...letters].map(digitLabel),
                ...DIGITS.filter((digit) => digit === keyDigit.value || keyDigit.free.includes(digit)).map(digitLabel),
              ]} />
          </div>}
          {keyDigit && <KeyOffer name={row.name} choice={keyDigit} disabled={disabled} />}
          <div className="wp-links">
            <WorkspaceLinks row={row} />
            {row.commands.length > 0 && <ul className="ws-links">{row.commands.map((command) => <li key={command}>{command} · Edit by hand</li>)}</ul>}
            {!row.keys.length && !row.benches.length && !row.commands.length && <p className="ws-muted">No keys or links yet. <button type="button" className="ws-link" onClick={() => onOpen({ kind: "keys" })}>Open Keys</button></p>}
            {row.id && <p className="ws-muted">ID <code aria-label="Workspace ID">{row.id}</code> · renaming keeps it</p>}
          </div>
        </Card>
        <Card id="ws-workspace-layout" title="Layout" className="wp-fill-layout">
          <LayoutTrail steps={trail} onOpen={onOpen} />
          <LayoutPicker label={`Layout for ${row.name}`} compact disabled={disabled} value={row.layout ?? null} onZones={() => openZones("workspace")}
            inherited={{ title: `Follow ${label}`, layout: displayLayout }} onChange={(layout: WorkspaceLayout | null) => edit({ kind: "layout", name: row.name, layout })} />
          {(zoneResolution.layout === "zones" || !!zoneSource?.workspace) && <div className="wp-zone-line">
            <ZoneThumbnail zones={zones.zones} portrait={isPortrait(display)} />
            <span><strong>{zones.name}</strong><small>{zonesFrom} · {plural(zones.zones.length, "zone")}</small></span>
            <button type="button" className="btn sm" disabled={disabled} onClick={() => openZones("display")}>Edit zones…</button>
          </div>}
          {display && (status.displays.length > 1 || own?.layout) && <div className="wp-inline-field">
            <span>On {display.name}</span>
            <Dropdown label={`Layout for ${row.name} on ${display.name}`} value={own?.layout ?? ""} disabled={disabled}
              onChange={(value) => {
                const settings = { ...own };
                const layout = LAYOUT_CHOICES.find((choice) => choice.value === value)?.value;
                if (layout) settings.layout = layout;
                else delete settings.layout;
                edit({ kind: "zones", update: { layouts: [], levels: [{ workspace: row.name, display: display.id, settings }] } });
              }}
              options={[
                { value: "", label: `Same as ${row.name}`, detail: layoutTitle(row.layout ?? displayLayout) },
                ...LAYOUT_CHOICES.map(({ value, title }) => ({ value, label: title })),
              ]} />
          </div>}
        </Card>
        <div className="wp-col">
          <WorkspaceActions row={row} status={status} benches={benches} disabled={disabled} edit={edit} removeAction={removeAction} />
        </div>
      </div>
      <p className="ws-muted wp-foot">{platform === "macos" || status.capabilities?.automation
        ? "Nimble runs each list from top to bottom, starting with the Workspace you leave. Actions run only while window management is on and unpaused."
        : "Workspace actions run while Nimble manages windows."}</p>
    </>
  );
}
