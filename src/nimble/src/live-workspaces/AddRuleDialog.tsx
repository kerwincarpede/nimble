import { useEffect, useId, useState } from "react";
import Dialog from "../app/Dialog";
import Disclosure from "../app/Disclosure";
import { Icon } from "../app/icons";
import { AppPicker, AppTile } from "../runtime/TargetFields";
import type { RuleSource } from "../runtime/api";
import type { Platform } from "../runtime/types";
import { workspace, type AppRule, type InstalledApp, type OpenWindow, type RuleChange, type WindowKind } from "../workspace/api";
import { installedApps } from "../workspace/apps";
import { appIdText } from "../workspace/profile";
import ManualId from "./ManualId";
import {
  CONSEQUENCES,
  PLACEMENT,
  RULE_NAMES,
  bundleIdForName,
  catalogBundleName,
  ruleForApp,
  ruleIdText,
  ruleNamesApp,
  rowForApp,
  rowForRule,
  type RuleChoice,
  type RuleRow,
} from "./ruleModel";

const ADD_CHOICES = ["layout", "float", "exclude"] as const;

const ADD_NAMES: Record<RuleChoice, string> = {
  layout: "Tile in the Workspace layout",
  float: RULE_NAMES.float,
  exclude: RULE_NAMES.exclude,
};

const ADD_HINTS: Record<RuleChoice, string> = {
  layout: "Tiles like any window, in the Workspace and at the sizes set above.",
  float: "Stays in its Workspace, where you put it.",
  exclude: "Nimble never moves, sizes or hides it.",
};

const ADD_ICONS: Record<RuleChoice, "tiles" | "float" | "exclude"> = { layout: "tiles", float: "float", exclude: "exclude" };

const MANUAL_LABEL: Record<Platform, string> = {
  macos: "Can’t find it? Enter its bundle ID or name",
  windows: "Can’t find it? Enter its program or app ID",
  linux: "Can’t find it? Enter its desktop entry ID or window class",
};

const KINDS: { value: WindowKind | ""; label: string }[] = [
  { value: "", label: "Any kind" },
  { value: "normal", label: "Normal" },
  { value: "dialog", label: "Dialog" },
  { value: "fixed-size", label: "Fixed size" },
];

/** A browser regex that previews a Rust `titleRegex`, turning leading
 *  inline flags such as `(?i)` into its flags, or null when the browser
 *  can't read it. Nimble checks the pattern itself when the rule is saved. */
function previewPattern(text: string): RegExp | null {
  const inline = /^\(\?([ims]+)\)/.exec(text);
  try {
    return inline ? new RegExp(text.slice(inline[0].length), `u${inline[1]}`) : new RegExp(text, "u");
  } catch {
    return null;
  }
}

/** The open windows of the picked app whose titles match what's typed, or
 *  why the pattern can't be checked. */
function matchingWindows(windows: OpenWindow[], apps: AppRule[], platform: Platform, title: string, pattern: boolean): OpenWindow[] | string {
  const named = ({ appName: name, app }: OpenWindow) => apps.some((rule) => ruleNamesApp(rule, platform, { name, app }));
  const text = title.trim();
  let test: (title: string) => boolean = () => true;
  if (text && pattern) {
    const regex = previewPattern(text);
    if (!regex) return "Nimble checks this pattern when you add the rule, so the open windows it matches can’t be listed here.";
    test = (title) => regex.test(title);
  } else if (text) {
    const lower = text.toLowerCase();
    test = (title) => title.toLowerCase().includes(lower);
  }
  return windows.filter((window) => named(window) && test(window.title));
}

interface Picked {
  label: string;
  ids: AppRule[];
  bundleId?: string;
}

/** A Workspace a rule can send windows to. */
export interface RuleWorkspace {
  id: string;
  name: string;
}

type SizeKey = "width" | "height" | "minWidth" | "minHeight";

interface Placement extends Record<SizeKey, string> {
  workspace: string;
  first: boolean;
  unreadable: SizeKey[];
}

const NO_PLACEMENT: Placement = { workspace: "", first: false, width: "", height: "", minWidth: "", minHeight: "", unreadable: [] };

const SIZE_LIMITS: Record<SizeKey, { min: number; max: number }> = {
  width: { min: 10, max: 100 },
  height: { min: 10, max: 100 },
  minWidth: { min: 1, max: 10000 },
  minHeight: { min: 1, max: 10000 },
};

const SIZE_KEYS = Object.keys(SIZE_LIMITS) as SizeKey[];

function invalidSize(placement: Placement, key: SizeKey): boolean {
  if (placement.unreadable.includes(key)) return true;
  if (!placement[key]) return false;
  const value = Number(placement[key]);
  const { min, max } = SIZE_LIMITS[key];
  return !Number.isInteger(value) || value < min || value > max;
}

/** The placement keys a rule saves: only those filled in. */
function placementChange(placement: Placement): Pick<RuleChange, "workspace" | "windows" | "width" | "height" | "minWidth" | "minHeight"> {
  return {
    ...(placement.workspace ? { workspace: placement.workspace, ...(placement.first ? { windows: "first" as const } : {}) } : {}),
    ...Object.fromEntries(SIZE_KEYS.filter((key) => placement[key]).map((key) => [key, Number(placement[key])])),
  };
}

function SizeFields({ keys, name, labels, placeholders, value, onChange }: {
  keys: [SizeKey, SizeKey];
  name: string;
  labels: [string, string];
  placeholders: [string, string];
  value: Placement;
  onChange: (next: Placement) => void;
}) {
  const errorId = useId();
  const [left, setLeft] = useState<SizeKey[]>([]);
  const shownInvalid = (key: SizeKey) => left.includes(key) && invalidSize(value, key);
  const { min, max } = SIZE_LIMITS[keys[0]];
  return (
    <span className="ar-pair" role="group" aria-label={name}>
      <span>{name}</span>
      {keys.map((key, index) => (
        <input key={key} type="number" className="input" min={min} max={max} step={1} inputMode="numeric" aria-label={labels[index]}
          placeholder={placeholders[index]} value={value[key]}
          aria-invalid={shownInvalid(key) || undefined} aria-describedby={shownInvalid(key) ? errorId : undefined}
          onBlur={() => setLeft((before) => before.includes(key) ? before : [...before, key])}
          onChange={(event) => {
            const { value: text, validity } = event.target;
            const unreadable = value.unreadable.filter((other) => other !== key);
            onChange({ ...value, [key]: text, unreadable: validity.badInput ? [...unreadable, key] : unreadable });
          }} />
      ))}
      {keys.some(shownInvalid) && <small className="msg bad" id={errorId} role="alert">Enter a whole number from {min} to {max}.</small>}
    </span>
  );
}

function PlacementFields({ ids, platform, workspaces, value, disabled, onChange }: {
  ids: string;
  disabled: boolean;
  platform: Platform;
  workspaces: RuleWorkspace[];
  value: Placement;
  onChange: (next: Placement) => void;
}) {
  const unit = platform === "macos" ? "points" : "pixels";
  return (
    <fieldset className="ar-match ar-place" disabled={disabled}>
      <legend>Where and how big?</legend>
      {disabled && <small className="ws-muted">Nimble never moves or sizes an excluded window.</small>}
      <label htmlFor={`${ids}-workspace`}>Workspace</label>
      <select id={`${ids}-workspace`} className="input" value={value.workspace} onChange={(event) => onChange({ ...value, workspace: event.target.value })}>
        <option value="">The one you are on</option>
        {workspaces.map((workspace) => <option key={workspace.id} value={workspace.id}>{workspace.name}</option>)}
      </select>
      <label className="ar-check">
        <input type="checkbox" checked={value.first} disabled={!value.workspace}
          onChange={(event) => onChange({ ...value, first: event.target.checked })} />
        Only the first window
      </label>
      <SizeFields keys={["width", "height"]} name="Size" labels={["Width, percent of the display", "Height, percent of the display"]}
        placeholders={["Width %", "Height %"]} value={value} onChange={onChange} />
      <small className="ws-muted">A floating window opens centred at this share of the display.</small>
      <span className="ar-pair" role="group" aria-label="Column width">
        <span>Column width</span>
        <span className="ws-muted">{value.width && !invalidSize(value, "width") ? `${value.width}% in Scrolling` : "Set by the width above, in Scrolling"}</span>
      </span>
      <SizeFields keys={["minWidth", "minHeight"]} name="Minimum size" labels={[`Minimum width, ${unit}`, `Minimum height, ${unit}`]}
        placeholders={["Width", "Height"]} value={value} onChange={onChange} />
      <small className="ws-muted">In {unit}. Tiled neighbours give way down to their own minimum; Zones ignore it.</small>
    </fieldset>
  );
}

/** What placed the window a rule is made from. */
function PlacedBy({ source }: { source: RuleSource }) {
  return (
    <section className="ar-placed" aria-label="What placed this window">
      <h3>What placed this window</h3>
      {source.placedBy.length
        ? <ul>{source.placedBy.map((reason) => <li key={reason}>{reason}</li>)}</ul>
        : <p className="ws-muted">No rule. Its Workspace layout placed it.</p>}
    </section>
  );
}

export default function AddRuleDialog({ platform, rows, workspaces = [], source, lookupBundleNames, saving, error, managing, isolated, shortName, onSave, onClose, onExisting }: {
  platform: Platform;
  /** The focused window to fill the rule from, with what placed it. */
  source?: RuleSource;
  workspaces?: RuleWorkspace[];
  rows: RuleRow[];
  lookupBundleNames: (ids: string[]) => Promise<Map<string, string>>;
  saving: boolean;
  error: string | null;
  managing: boolean;
  isolated: boolean;
  shortName: (row: RuleRow | undefined) => string;
  onSave: (change: RuleChange) => void;
  onClose: () => void;
  onExisting: (row: RuleRow) => void;
}) {
  const ids = useId();
  const [last, setLast] = useState<InstalledApp | null>(null);
  const [picked, setPicked] = useState<Picked | null>(null);
  const [choice, setChoice] = useState<RuleChoice | null>(null);
  const [manual, setManual] = useState(false);
  const [title, setTitle] = useState(source?.title ?? "");
  const [pattern, setPattern] = useState(false);
  const [kind, setKind] = useState<WindowKind | "">(source && source.kind !== "normal" ? source.kind : "");
  const [from, setFrom] = useState(source);
  const [sourceMissing, setSourceMissing] = useState(false);
  // New rule from this window: find the focused window among the open ones to know its app.
  useEffect(() => {
    if (!source) return;
    let current = true;
    workspace({ kind: "openWindows" })
      .then((found) => {
        if (!current) return;
        const windows = found?.windows ?? [];
        const same = windows.filter((window) => window.appName === source.appName);
        const window = same.find((candidate) => candidate.title === source.title) ?? same[0];
        if (window) setPicked((current) => current ?? { label: window.appName, ids: [ruleForApp(window.app)] });
        else setSourceMissing(true);
      })
      .catch(() => current && setSourceMissing(true));
    return () => {
      current = false;
    };
  }, [source]);
  const [placement, setPlacement] = useState<Placement>(NO_PLACEMENT);
  const [open, setOpen] = useState<OpenWindow[]>([]);
  const pickedApps = picked !== null;
  useEffect(() => {
    if (!pickedApps) return;
    let current = true;
    workspace({ kind: "openWindows" })
      .then((found) => { if (current) setOpen(found?.windows ?? []); })
      .catch(() => {});
    return () => {
      current = false;
    };
  }, [pickedApps]);
  useEffect(() => {
    let current = true;
    workspace({ kind: "lastApp" }).then((app) => current && setLast(app)).catch(() => {});
    return () => {
      current = false;
    };
  }, []);

  const bundleId = picked?.bundleId;
  useEffect(() => {
    if (!bundleId) return;
    let current = true;
    void installedApps()
      .then(async (apps) => catalogBundleName(bundleId, apps) ?? (await lookupBundleNames([bundleId])).get(bundleId))
      .then((name) => {
        if (current) setPicked((previous) => previous?.bundleId === bundleId
          ? { label: name ?? previous.label, ids: previous.ids }
          : previous);
      });
    return () => {
      current = false;
    };
  }, [bundleId, lookupBundleNames]);

  const pickApp = (app: InstalledApp) => {
    const existing = rowForApp(rows, platform, app);
    if (existing) onExisting(existing);
    else setPicked({ label: app.name, ids: [ruleForApp(app.app)] });
  };
  const pickRule = (rule: AppRule) => {
    const existing = rowForRule(rows, rule);
    if (existing) onExisting(existing);
    else setPicked({
      label: ruleIdText(rule).replace(/^(name|class): /, ""),
      ids: [rule],
      bundleId: bundleIdForName(rule, platform),
    });
  };
  const back = () => {
    setPicked(null);
    setChoice(null);
    setTitle("");
    setPattern(false);
    setKind("");
    setPlacement(NO_PLACEMENT);
    setFrom(undefined);
  };
  const lastRow = last ? rowForApp(rows, platform, last) : undefined;

  if (!picked) {
    return (
      <Dialog title="Add rule" eyebrow="App rules" onClose={onClose} className="ar-dialog"
        footer={<button type="button" className="btn ghost" onClick={onClose}>Cancel</button>}>
        <div className="dlg-body ar-add">
          {from && (sourceMissing
            ? <p className="ws-muted" role="status">Nimble can’t find the {from.appName} window any more. Choose its app below.</p>
            : <p className="ws-muted" role="status">Finding the {from.appName} window…</p>)}
          {from && <PlacedBy source={from} />}
          {last && (
            <section className="ar-last" aria-label="The app you used last">
              <AppTile name={last.name} size={32} />
              <span className="ar-name">
                <strong>{last.name}</strong>
                <small>The app you used last · <span className="mono">{appIdText(last.app)}</span>{lastRow && ` · ${shortName(lastRow)}`}</small>
              </span>
              <button type="button" className="btn ink" onClick={() => pickApp(last)}>Choose {last.name}</button>
            </section>
          )}
          <h3>{last ? "Or search installed apps" : "Search installed apps"}</h3>
          <AppPicker platform={platform} title="Installed apps" programs manualEntry={false} searchLabel="Search installed apps"
            note={(app) => shortName(rowForApp(rows, platform, app))}
            onClose={onClose} onPick={(name, app) => pickApp({ name, app })} />
          <button type="button" className="link-btn" aria-expanded={manual} onClick={() => setManual(!manual)}>{MANUAL_LABEL[platform]}</button>
          {manual && <ManualId platform={platform} label="ID or name" action="Choose" onAdd={pickRule} />}
        </div>
      </Dialog>
    );
  }

  const add = () => {
    if (!choice) return;
    const text = title.trim();
    onSave({
      label: picked.label, apps: picked.ids, rule: PLACEMENT[choice],
      ...(text ? pattern ? { titleRegex: text } : { title: text } : {}),
      ...(kind ? { kind } : {}),
      ...(choice === "exclude" ? {} : placementChange(placement)),
    });
  };
  // Tiling needs no rule of its own, so a tiled rule must send or size its windows.
  const tileNeedsPlacement = choice === "layout" && placement.unreadable.length === 0 && Object.keys(placementChange(placement)).length === 0;
  const invalidSizes = choice !== "exclude" && SIZE_KEYS.some((key) => invalidSize(placement, key));
  const cannotTile = choice === "layout" && platform === "macos" && kind === "fixed-size";
  const matches = matchingWindows(open, picked.ids, platform, title, pattern);
  // The open windows come front first, so the first of the app's is the one used last.
  const lastWindow = (matchingWindows(open, picked.ids, platform, "", false) as OpenWindow[]).find((window) => window.title.trim() !== "");
  const narrowed = title.trim() !== "" || kind !== "";
  return (
    <Dialog title={`Rule for ${picked.label}`} eyebrow="Add rule" onClose={() => { if (!saving) onClose(); }} scrimCloses={!saving} className="ar-dialog"
      footer={<>
        <span className="ws-muted ar-applies">Applies within a second.{managing ? "" : " No window moves until management is on."}</span>
        <button type="button" className="btn" disabled={saving} onClick={back}>Back</button>
        <button type="button" className="btn ghost" disabled={saving} onClick={onClose}>Cancel</button>
        <button type="button" className="btn ink" disabled={saving || !choice || !!bundleId || tileNeedsPlacement || cannotTile || invalidSizes} onClick={add}>{saving ? "Saving…" : "Add rule"}</button>
      </>}>
      <div className="dlg-body ar-add">
        <p className="ws-muted mono">{picked.ids.map(ruleIdText).join(" · ")}</p>
        {from && <PlacedBy source={from} />}
        <fieldset className="ar-match">
          <legend>Which of its windows?</legend>
          <label htmlFor={`${ids}-title`}>Window title</label>
          <input id={`${ids}-title`} type="text" className="input" value={title} placeholder="Any title" spellCheck={false}
            onChange={(event) => setTitle(event.target.value)} />
          {lastWindow && title.trim() === "" && (
            <button type="button" className="ws-link ar-fill" onClick={() => {
              setTitle(lastWindow.title);
              setPattern(false);
            }}>Use the title of the {picked.label} window you used last: “{lastWindow.title}”</button>
          )}
          <label className="ar-check">
            <input type="checkbox" checked={pattern} onChange={(event) => setPattern(event.target.checked)} />
            Match as pattern
          </label>
          <label htmlFor={`${ids}-kind`}>Window kind</label>
          <select id={`${ids}-kind`} className="input" value={kind} onChange={(event) => setKind(event.target.value as WindowKind | "")}>
            {KINDS.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}
          </select>
          {narrowed && (typeof matches === "string"
            ? <p className="ws-muted" role="status">{matches}</p>
            : (
              <section aria-label="Open windows it matches">
                <p className="ws-muted" role="status">
                  {matches.length === 0 ? "No open window matches yet." : `Matches ${matches.length} open ${matches.length === 1 ? "window" : "windows"}${kind ? ", whatever their kind" : ""}.`}
                </p>
                {matches.length > 0 && <ul className="ar-windows">{matches.map((window) => <li key={window.id}>{window.title || "Untitled"}</li>)}</ul>}
              </section>
            ))}
        </fieldset>
        <PlacementFields ids={ids} platform={platform} workspaces={workspaces} value={placement}
          disabled={choice === "exclude"} onChange={setPlacement} />
        <fieldset className="ar-cards">
          <legend>What should Nimble do with {picked.label}?</legend>
          {ADD_CHOICES.map((option) => (
            <label key={option} className={`ar-card${choice === option ? " on" : ""}`}>
              <input type="radio" name={`${ids}-rule`} value={option} checked={choice === option} data-autofocus={option === "float" || undefined}
                onChange={() => setChoice(option)} />
              <Icon name={ADD_ICONS[option]} />
              <span><strong>{ADD_NAMES[option]}</strong><small>{ADD_HINTS[option]}</small></span>
            </label>
          ))}
        </fieldset>
        {cannotTile && <p className="ws-muted" role="status">On macOS, Nimble can’t tile a window that can’t be resized. Choose {ADD_NAMES.float} instead.</p>}
        {tileNeedsPlacement && !cannotTile && <p className="ws-muted" role="status">Choose a Workspace or a size above, so the rule has something to do.</p>}
        {choice === "exclude" && isolated && (
          <p className="ar-note"><Icon name="info" />If {picked.label} has windows parked on a hidden Workspace, Nimble brings them back into view first. The rule shows Releasing until they’re back.</p>
        )}
        {error && <p className="msg bad" role="alert">{error}</p>}
        <Disclosure className="ar-means" title="What each rule means">
          <table>
            <thead><tr><th scope="col"><span className="ws-announcement">Effect</span></th>
              {(["layout", "float", "exclude"] as const).map((option) => <th key={option} scope="col" className={choice === option ? "on" : undefined}>{RULE_NAMES[option]}</th>)}
            </tr></thead>
            <tbody>{CONSEQUENCES.map((row) => (
              <tr key={row.label}>
                <th scope="row">{row.label}</th>
                {(["layout", "float", "exclude"] as const).map((option) => {
                  const [yes, word] = row.cells[option];
                  return <td key={option} className={`${yes ? "yes" : "no"}${choice === option ? " on" : ""}`}><Icon name={yes ? "check" : "x"} />{word}</td>;
                })}
              </tr>
            ))}</tbody>
          </table>
          <p className="ws-muted">{RULE_NAMES.exclude} takes priority over {RULE_NAMES.float} and saved Bench placements.</p>
        </Disclosure>
      </div>
    </Dialog>
  );
}
