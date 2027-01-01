import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Segmented } from "../app/controls";
import { Icon } from "../app/icons";
import { hereName } from "../app/platform";
import { AppPicker, AppTile } from "../runtime/TargetFields";
import type { RuleSource } from "../runtime/api";
import { unquoted, type Platform } from "../runtime/types";
import type { InstalledApp, PendingExclusionRelease, RuleChange } from "../workspace/api";
import { manualAppId, useInstalledApps } from "../workspace/apps";
import AddRuleDialog, { type RuleWorkspace } from "./AddRuleDialog";
import BuiltInExclusions from "./BuiltInExclusions";
import ReturnReopenedApps from "./ReturnReopenedApps";
import ManualId from "./ManualId";
import { plural } from "./page";
import { PageHead } from "./PageParts";
import type { AppRulesState } from "./useAppRules";
import { useRuleNames } from "./useRuleNames";
import type { ManagementStatus } from "./api";
import {
  PLACEMENT,
  ruleHint,
  RULE_NAMES,
  SHORT_RULE_NAMES,
  filterRows,
  joinNames,
  otherPlatformRules,
  pendingFor,
  ruleForApp,
  ruleIdText,
  ruleNamesApp,
  rowName,
  sameRule,
  type RuleChoice,
  type RuleFilter,
  type RuleRow,
} from "./ruleModel";

const MATCHES: Record<Platform, string> = {
  macos: "Rules match this Mac’s bundle IDs or app names.",
  windows: "Rules match this PC’s programs or app IDs.",
  linux: "Rules match this computer’s desktop entry IDs or window classes.",
};

function bare(row: RuleRow) {
  return row.ids.map((id) => ({ ...id, label: undefined }));
}

function Pending({ releases, busy, onRetry, onRecover }: {
  releases: PendingExclusionRelease[];
  busy: boolean;
  onRetry: () => void;
  onRecover: () => void;
}) {
  const blocked = releases.filter((release) => release.state === "blocked");
  if (blocked.length) {
    const reasons = [...new Set(blocked.map((release) => release.reason).filter(Boolean))].join(" ");
    return (
      <div className="ar-pending bad" role="alert">
        <Icon name="warn" />
        <span>
          <b>Not released yet</b> · {blocked.length === 1 ? "A window" : `${blocked.length} windows`} didn’t come back from {joinNames(blocked.map((release) => release.workspace))}.
          {reasons && ` ${reasons}`} The rule is saved; Nimble keeps managing {blocked.length === 1 ? "it" : "them"} until {blocked.length === 1 ? "it’s" : "they’re"} back.
        </span>
        <span className="ar-pending-actions">
          <button type="button" className="btn sm" disabled={busy} onClick={onRetry}>Try again</button>
          <button type="button" className="btn sm" disabled={busy} onClick={onRecover}>Bring all windows back</button>
        </span>
      </div>
    );
  }
  return (
    <p className="ar-pending" role="status">
      <span className="spin" aria-hidden="true" /><span className="ar-working">Working</span>
      <span><b>Releasing</b> · {plural(releases.length, "parked window")} {releases.length === 1 ? "is" : "are"} coming back into view first. Nimble still manages {releases.length === 1 ? "it" : "them"} until then.</span>
    </p>
  );
}

function RuleEditor({ row, platform, busy, onSave, onClose }: {
  row: RuleRow;
  platform: Platform;
  busy: boolean;
  onSave: (change: RuleChange) => Promise<boolean>;
  onClose: () => void;
}) {
  const name = useId();
  const [choice, setChoice] = useState<RuleChoice>(row.kind);
  const [covered, setCovered] = useState<string | null>(null);
  const currentRule = useRef<HTMLInputElement>(null);
  useEffect(() => currentRule.current?.focus(), []);
  const others = row.ids.length > 1;
  const label = rowName(row);
  return (
    <div className="ar-editor" data-unfinished onKeyDown={(event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        onClose();
      }
    }}>
      <fieldset className="ar-choices">
        <legend>Rule for {label}</legend>
        {(["layout", "float", "exclude"] as const).map((option) => (
          <label key={option} className={`ar-choice${choice === option ? " on" : ""}`}>
            <input type="radio" name={name} value={option} checked={choice === option}
              ref={row.kind === option ? currentRule : undefined}
              onChange={() => setChoice(option)} />
            <Icon name={option === "layout" ? "tiles" : option} />
            <span><strong>{RULE_NAMES[option]}</strong><small>{option === "layout" ? "Removes the rule. Placed by the layout, like any app." : ruleHint(option, platform)}</small></span>
          </label>
        ))}
      </fieldset>
      <div className="ar-editor-foot">
        <button type="button" className="btn ghost" disabled={busy} onClick={onClose}>Cancel</button>
        <button type="button" className="btn ink" disabled={busy || choice === row.kind}
          onClick={() => void onSave({ label: row.label, apps: bare(row), rule: PLACEMENT[choice] })}>
          {choice === "layout" ? "Remove rule" : "Save"}
        </button>
      </div>
      <div className="ar-ids">
        <h4>IDs this rule covers</h4>
        <ul>
          {row.ids.map((id) => (
            <li key={ruleIdText(id)}>
              <code>{ruleIdText(id)}</code>
              {others && <button type="button" className="link-btn" disabled={busy} aria-label={`Remove ${ruleIdText(id)} from ${label}`}
                onClick={() => void onSave({ label: row.label, apps: bare(row).filter((other) => !sameRule(other, id)), rule: PLACEMENT[row.kind], remove: [id] })}>Remove</button>}
            </li>
          ))}
        </ul>
        <ManualId platform={platform} label={`Add another ID to ${label}, such as a helper app`} action="Add ID"
          onAdd={(rule) => {
            const existing = row.ids.find((id) => sameRule(id, rule));
            setCovered(existing ? `${ruleIdText(existing)} is already in this rule.` : null);
            return existing ? undefined : onSave({ label: row.label, apps: [...bare(row), rule], rule: PLACEMENT[row.kind] });
          }} />
        {covered && <p className="ws-muted" role="status">{covered}</p>}
      </div>
    </div>
  );
}

function OverlayCard({ overlay, platform, apps, disabled, onChange }: {
  overlay: string;
  platform: Platform;
  apps: InstalledApp[] | null;
  disabled: boolean;
  onChange: (app: string) => Promise<boolean>;
}) {
  const [choosing, setChoosing] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const card = useRef<HTMLElement>(null);
  const rule = ruleForApp(manualAppId(overlay, platform));
  const known = apps?.find((app) => ruleNamesApp(rule, platform, app) || app.name.toLowerCase() === overlay.toLowerCase());
  const name = known?.name ?? overlay;
  const close = () => {
    setChoosing(false);
    toggle.current?.focus();
  };
  const choose = async (app: string) => {
    if (!(await onChange(app))) return;
    const now = document.activeElement;
    if (now === document.body || card.current?.contains(now)) close();
    else setChoosing(false);
  };
  return (
    <section ref={card} className="ar-overlay" aria-label="Overlay app">
      {overlay ? <AppTile name={name} size={30} /> : <span className="ar-overlay-empty" aria-hidden="true" />}
      <div>
        <strong>{overlay ? `${name} follows focus` : "No overlay app"}</strong>
        <small>{overlay ? "Shows over whichever Workspace you’re in, on any display, and never takes focus." : "An overlay app shows over whichever Workspace you’re in and never takes focus, such as a dictation app."}</small>
      </div>
      <span className="ws-actions">
        <button ref={toggle} type="button" className="btn sm" disabled={disabled} aria-expanded={choosing} onClick={() => setChoosing(!choosing)}>{overlay ? "Change app" : "Choose app"}</button>
        {overlay && <button type="button" className="btn sm" disabled={disabled} onClick={() => void choose("")}>Turn off</button>}
      </span>
      {choosing && !disabled && (
        <div className="ar-overlay-pick" data-unfinished>
          <AppPicker platform={platform} title="Choose the overlay app" programs manualEntry={false} onClose={close}
            onPick={(_, app) => void choose(app.kind === "exe" ? app.path : app.id)} />
          <OverlayText platform={platform} onSet={(app) => void choose(app)} />
        </div>
      )}
    </section>
  );
}

const OVERLAY_ENTRY: Record<Platform, string> = {
  macos: "Or enter its name or bundle ID",
  windows: "Or enter its executable or AUMID",
  linux: "Or enter its desktop ID",
};

function OverlayText({ platform, onSet }: { platform: Platform; onSet: (app: string) => void }) {
  const [text, setText] = useState("");
  const submit = () => onSet(unquoted(text, platform).trim());
  return (
    <div className="ar-manual">
      <label className="ws-field">
        <span>{OVERLAY_ENTRY[platform]}</span>
        <input className="mono" value={text} autoComplete="off" spellCheck={false} onChange={(event) => setText(event.currentTarget.value)}
          onKeyDown={(event) => {
            if (event.key !== "Enter" || !text.trim()) return;
            event.preventDefault();
            submit();
          }} />
      </label>
      <button type="button" className="btn" disabled={!text.trim()} onClick={submit}>Use this app</button>
    </div>
  );
}

const KIND_NAMES = { normal: "normal", dialog: "dialog", "fixed-size": "fixed-size" } as const;

/** Names the windows a title or kind rule covers, such as "Rider dialogs
 *  titled ^Sett", or null for a rule that covers the whole app. */
function narrowedName(rule: RuleChange, name: string): string | null {
  const title = rule.titleRegex ?? rule.title;
  if (!title && !rule.kind) return null;
  const windows = rule.kind ? `${name} ${KIND_NAMES[rule.kind]} windows` : `${name} windows`;
  if (!title) return windows;
  return `${windows} ${rule.titleRegex ? "with titles matching" : "titled"} ${title}`;
}

const NOT_LISTED = "This rule isn’t listed here: open the configuration to change or remove it under [[tiling.rules]].";

function tiledPlacement(rule: RuleChange, workspaces: RuleWorkspace[] = []): string {
  const sized = rule.width || rule.height || rule.minWidth || rule.minHeight;
  const size = sized ? "the sizes you set" : "";
  if (!rule.workspace) return size && `Opens at ${size}`;
  const name = workspaces.find(({ id }) => id === rule.workspace)?.name ?? rule.workspace;
  return `${rule.windows === "first" ? "Its first window opens" : "New windows open"} on ${name}${size && `, at ${size}`}`;
}

export default function AppRulesPanel({ state, platform, workspaces, fromWindow, overlay, status, saveStatus, editable, busy, onOverlay, onRecover, onRetry, onCode }: {
  state: AppRulesState;
  /** The window **New rule from this window** opens **Add rule** for. */
  fromWindow?: RuleSource;
  /** The Workspaces a rule can send windows to. */
  workspaces?: RuleWorkspace[];
  platform: Platform;
  overlay: string;
  status: ManagementStatus;
  saveStatus: ReactNode;
  editable: boolean;
  busy: boolean;
  onOverlay: (app: string) => Promise<boolean>;
  onRecover: () => void;
  onRetry: () => void;
  onCode: () => void;
}) {
  const { rules, error, saving, save, switchBuiltIn, switchReturnReopened, reload } = state;
  const apps = useInstalledApps();
  const [filter, setFilter] = useState<RuleFilter>("all");
  const [text, setText] = useState("");
  const [open, setOpen] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const [source, setSource] = useState<RuleSource | undefined>(undefined);
  const [sourceSeen, setSourceSeen] = useState<RuleSource | undefined>(undefined);
  if (fromWindow !== sourceSeen) {
    setSourceSeen(fromWindow);
    if (fromWindow) {
      setSource(fromWindow);
      setAdding(true);
    }
  }
  const [announcement, setAnnouncement] = useState("");
  const focusLabel = useRef<string | null>(null);
  const addButton = useRef<HTMLButtonElement>(null);
  const filterField = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const { rows, lookup } = useRuleNames(rules, platform, apps);
  const shown = filterRows(rows, text, filter);
  const releases = status.pendingExclusionReleases ?? rules?.pendingReleases ?? [];
  const listed = new Set(shown.filter((row) => row.kind === "exclude").flatMap((row) => pendingFor(row, releases)));
  const unlisted = releases.filter((release) => !listed.has(release));
  const elsewhere = rules?.unlisted ?? 0;
  const locked = !rules || !!rules.problem || saving;

  useEffect(() => {
    const label = focusLabel.current;
    if (label === null || saving || adding) return;
    const button = [...(list.current?.querySelectorAll<HTMLButtonElement>("[data-rule]") ?? [])]
      .find((element) => element.dataset.rule === label.toLowerCase());
    (button ?? addButton.current)?.focus();
    focusLabel.current = null;
  }, [open, saving, rules, adding]);

  const change = async (rule: RuleChange, message: string) => {
    focusLabel.current = rule.label ?? "";
    if (await save(rule)) {
      setOpen(null);
      setAnnouncement(message);
      return true;
    }
    focusLabel.current = null;
    return false;
  };
  const switchExclusion = async (id: string, on: boolean, label: string) => {
    if (await switchBuiltIn(id, on)) setAnnouncement(`${label}: ${on ? "excluded by default" : "no longer excluded by default"}.`);
  };
  const switchReopened = async (on: boolean) => {
    if (await switchReturnReopened(on)) setAnnouncement(on ? "Reopened apps return to their Workspace." : "Reopened apps open on the Workspace you are on.");
  };
  const describe = (rule: RuleChange, name = rule.label ?? "The app") => {
    const placed = rule.rule === "useWorkspaceLayout" ? tiledPlacement(rule, workspaces) : "";
    if (placed) return `${narrowedName(rule, name) ?? name}: ${placed}. ${NOT_LISTED}`;
    if (rule.rule === "useWorkspaceLayout") return `Removed the rule for ${name}. It uses the Workspace layout.`;
    const placement = rule.rule === "floatOnWorkspace" ? SHORT_RULE_NAMES.float : SHORT_RULE_NAMES.exclude;
    const narrowed = narrowedName(rule, name);
    return narrowed
      ? `${narrowed}: ${placement}. Other ${name} windows keep their rule. ${NOT_LISTED}`
      : `${name}: ${placement}.`;
  };
  const counts = { all: rows.length, float: rows.filter((row) => row.kind === "float").length, exclude: rows.filter((row) => row.kind === "exclude").length };
  const others = rules ? otherPlatformRules(rules, platform) : 0;
  const addRule = <button ref={addButton} type="button" className="btn ink" disabled={locked} onClick={() => {
    if (!rows.length) {
      setFilter("all");
      setText("");
    }
    setSource(undefined);
    setAdding(true);
  }}><Icon name="plus" />Add rule</button>;

  return (
    <div className="wp-page ar">
      <PageHead title="App rules" scope="Every Workspace" saveStatus={saveStatus} tools={rows.length + elsewhere > 0 && addRule}
        sub={rows.length + elsewhere > 0 ? `${plural(rows.length + elsewhere, "rule")} on ${hereName(platform)}. Apps without a rule use the Workspace layout.` : undefined} />
      <div className={announcement.endsWith(NOT_LISTED) ? "notice info" : "ws-announcement"} role="status">{announcement}</div>
      {error && <div className="notice bad" role="alert">
        <Icon name="warn" /><div>{error} <button type="button" className="btn" onClick={() => void reload()}>Reload</button></div>
      </div>}
      {rules?.problem && <div className="notice bad" role="alert">
        <Icon name="warn" /><div>{rules.problem} <button type="button" className="ws-link" onClick={onCode}>Open configuration</button></div>
      </div>}
      {rules && rules.problems.length > 0 && (
        <div className="notice warn" role="status">
          <Icon name="warn" />
          <div>
            <strong>{rules.problems.length === 1 ? "An app rule matches nothing" : `${rules.problems.length} app rules match nothing`}</strong>
            <ul className="ws-links">{rules.problems.map((problem) => <li key={problem}>{problem}</li>)}</ul>
            <button type="button" className="ws-link" onClick={onCode}>Open configuration</button>
          </div>
        </div>
      )}
      <div className="wp-rules-grid"><div className="wp-col">
      {!rules && !error && <p role="status">Loading app rules…</p>}
      {rules && (
        <>
          {rows.length > 0 && <div className="ar-filters">
            <label className="search ar-search">
              <Icon name="search" />
              <input ref={filterField} type="search" aria-label="Filter rules" placeholder="Filter rules" value={text} onChange={(event) => setText(event.currentTarget.value)} />
            </label>
            <Segmented label="Show rules" size="sm" value={filter} onChange={setFilter} options={[
              { value: "all", label: `All ${counts.all}` },
              { value: "float", label: `${SHORT_RULE_NAMES.float} ${counts.float}` },
              { value: "exclude", label: `${SHORT_RULE_NAMES.exclude} ${counts.exclude}` },
            ]} />
          </div>}
          {unlisted.length > 0 && <Pending releases={unlisted} busy={busy} onRecover={onRecover} onRetry={onRetry} />}
          {elsewhere > 0 && <div className="notice info">
            <div>{elsewhere === 1 ? "1 rule isn’t listed here, because it sends windows to a Workspace, sets a size, or matches a title or kind." : `${elsewhere} rules aren’t listed here, because they send windows to a Workspace, set a size, or match a title or kind.`} <button type="button" className="ws-link" onClick={onCode}>Open configuration</button></div>
          </div>}
          {rows.length === 0 ? elsewhere === 0 && (
            <div className="ws-card wp-card ar-empty">
              <header className="wp-card-h">
                <h2>No app rules yet</h2>
                {addRule}
              </header>
              <p>Every app uses its Workspace’s layout.</p>
            </div>
          ) : shown.length === 0 ? (
            <div className="ws-card wp-card ar-empty">
              <p>No rules match.</p>
              <button type="button" className="btn" onClick={() => {
                setText("");
                setFilter("all");
                filterField.current?.focus();
              }}>Clear filter</button>
            </div>
          ) : (
            <ul ref={list} className="ar-list" aria-label="App rules">
              {shown.map((row) => {
                const pending = row.kind === "exclude" ? pendingFor(row, releases) : [];
                const editing = open === row.key;
                const label = rowName(row);
                return (
                  <li key={row.key} className={`ar-row ${row.kind}`}>
                    <div className="ar-line">
                      <AppTile name={label} size={30} />
                      <span className="ar-name">
                        <strong>{label}</strong>
                        <small className="mono">{row.ids.map(ruleIdText).join(" · ")}</small>
                      </span>
                      <button type="button" className="ar-rule" data-rule={row.label.toLowerCase()} aria-expanded={editing} disabled={locked && !editing}
                        aria-label={`${label}: ${SHORT_RULE_NAMES[row.kind]}. Change rule`}
                        onClick={() => setOpen(editing ? null : row.key)}>
                        <Icon name={row.kind} />{SHORT_RULE_NAMES[row.kind]}<Icon name="chev" className="ar-down" />
                      </button>
                    </div>
                    {pending.length > 0 && <Pending releases={pending} busy={busy} onRecover={onRecover} onRetry={onRetry} />}
                    {editing && <RuleEditor row={row} platform={platform} busy={saving}
                      onSave={(rule) => change(rule, describe(rule, label))}
                      onClose={() => {
                        focusLabel.current = row.label;
                        setOpen(null);
                      }} />}
                  </li>
                );
              })}
            </ul>
          )}
          <p className="ws-muted ar-foot">
            {MATCHES[platform]} Rules for other computers’ apps in the same file are kept and shown when you use Nimble there.
            {others > 0 && ` ${plural(others, "rule")} here ${others === 1 ? "is" : "are"} for another computer.`}
          </p>
          <ReturnReopenedApps on={rules.returnReopenedApps} disabled={!!rules.problem || saving} onSwitch={(on) => void switchReopened(on)} />
          <BuiltInExclusions groups={rules.builtInExclusions} disabled={!!rules.problem}
            onSwitch={(id, on, label) => void switchExclusion(id, on, label)} />
        </>
      )}
      </div>
      <div className="wp-col">
        <OverlayCard overlay={overlay} platform={platform} apps={apps} disabled={!editable} onChange={onOverlay} />
      </div></div>
      {adding && rules && (
        <AddRuleDialog platform={platform} rows={rows} workspaces={workspaces} lookupBundleNames={lookup} saving={saving} error={error} managing={status.ownership === "manager" && !status.paused}
          source={source}
          isolated={status.workspaceMode === "isolated"} shortName={(row) => (row ? SHORT_RULE_NAMES[row.kind] : SHORT_RULE_NAMES.layout)}
          onClose={() => setAdding(false)}
          onExisting={(row) => {
            setAdding(false);
            setFilter("all");
            setText("");
            setOpen(row.key);
            setAnnouncement(`${rowName(row)} already has a rule: ${SHORT_RULE_NAMES[row.kind]}. Change it here.`);
          }}
          onSave={async (rule) => {
            if (await change(rule, describe(rule))) setAdding(false);
          }} />
      )}
    </div>
  );
}
