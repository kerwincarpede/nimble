import { useEffect, useId, useState } from "react";
import Dialog from "../app/Dialog";
import Disclosure from "../app/Disclosure";
import { Icon } from "../app/icons";
import { AppPicker, AppTile } from "../runtime/TargetFields";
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
  rowForApp,
  rowForRule,
  type RuleKind,
  type RuleRow,
} from "./ruleModel";

const ADD_HINTS: Record<RuleKind, string> = {
  float: "Stays in its Workspace, where you put it.",
  exclude: "Nimble never moves, sizes or hides it.",
};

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
function matchingWindows(windows: OpenWindow[], apps: AppRule[], title: string, pattern: boolean): OpenWindow[] | string {
  const keys = new Set(apps.map((app) => JSON.stringify(app)));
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
  return windows.filter((window) => keys.has(JSON.stringify(ruleForApp(window.app))) && test(window.title));
}

interface Picked {
  label: string;
  ids: AppRule[];
  bundleId?: string;
}

export default function AddRuleDialog({ platform, rows, lookupBundleNames, saving, error, managing, isolated, shortName, onSave, onClose, onExisting }: {
  platform: Platform;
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
  const [choice, setChoice] = useState<RuleKind | null>(null);
  const [manual, setManual] = useState(false);
  const [title, setTitle] = useState("");
  const [pattern, setPattern] = useState(false);
  const [kind, setKind] = useState<WindowKind | "">("");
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
  const lastRow = last ? rowForApp(rows, platform, last) : undefined;

  if (!picked) {
    return (
      <Dialog title="Add rule" eyebrow="App rules" onClose={onClose} className="ar-dialog"
        footer={<button type="button" className="btn ghost" onClick={onClose}>Cancel</button>}>
        <div className="dlg-body ar-add">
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
          <AppPicker platform={platform} title="Installed apps" manualEntry={false} searchLabel="Search installed apps"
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
    });
  };
  const matches = matchingWindows(open, picked.ids, title, pattern);
  // The open windows come front first, so the first of the app's is the one used last.
  const lastWindow = (matchingWindows(open, picked.ids, "", false) as OpenWindow[]).find((window) => window.title.trim() !== "");
  const narrowed = title.trim() !== "" || kind !== "";
  return (
    <Dialog title={`Rule for ${picked.label}`} eyebrow="Add rule" onClose={() => { if (!saving) onClose(); }} scrimCloses={!saving} className="ar-dialog"
      footer={<>
        <span className="ws-muted ar-applies">Applies within a second.{managing ? "" : " No window moves until management is on."}</span>
        <button type="button" className="btn" disabled={saving} onClick={() => setPicked(null)}>Back</button>
        <button type="button" className="btn ghost" disabled={saving} onClick={onClose}>Cancel</button>
        <button type="button" className="btn ink" disabled={saving || !choice || !!bundleId} onClick={add}>{saving ? "Saving…" : "Add rule"}</button>
      </>}>
      <div className="dlg-body ar-add">
        <p className="ws-muted mono">{picked.ids.map(ruleIdText).join(" · ")}</p>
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
        <fieldset className="ar-cards">
          <legend>What should Nimble do with {picked.label}?</legend>
          {(["float", "exclude"] as const).map((option) => (
            <label key={option} className={`ar-card${choice === option ? " on" : ""}`}>
              <input type="radio" name={`${ids}-rule`} value={option} checked={choice === option} data-autofocus={option === "float" || undefined}
                onChange={() => setChoice(option)} />
              <Icon name={option} />
              <span><strong>{RULE_NAMES[option]}</strong><small>{ADD_HINTS[option]}</small></span>
            </label>
          ))}
        </fieldset>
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
