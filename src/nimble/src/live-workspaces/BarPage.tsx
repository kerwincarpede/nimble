import { useEffect, useId, useRef, useState, useSyncExternalStore, type ReactNode } from "react";
import { Fader, Switch } from "../app/controls";
import { hasMenuBar, useHost } from "../app/platform";
import { AiUsageChoices } from "../bar/AiUsageAccounts";
import { accountName, aiUsageSettings } from "../bar/aiAccounts";
import { setting, subscribeSettings } from "../runtime/settingStore";
import Dropdown from "../app/Dropdown";
import type { BarDisplayStatus, BarPresetRules, BarSettingsRequest, BarPresetSummary, LayoutNoticeSettings, LayoutNoticeStyle, PresetProblem } from "../bar/api";
import BarPreview, { type BarNumbers } from "../bar/BarPreview";
import EditLook from "../bar/EditLook";
import { Icon } from "../app/icons";
import { DEFAULT_LAYOUT_NOTICE } from "../bar/notice/layoutNotice";
import { DEFAULT_PRESET, storedPreset } from "../bar/preset";
import { WIDGETS } from "../bar/widgets";
import { Card, PageHead } from "./PageParts";
import type { BarSettings } from "./useBarSettings";

const NOTICE_STYLES: { value: LayoutNoticeStyle; label: string; text: string }[] = [
  { value: "drop", label: "Drop", text: "A small tab drops from the notch with the new layout’s name." },
  { value: "bar", label: "In the bar", text: "The new layout briefly takes the place of the Workspace numbers." },
  { value: "all", label: "All layouts", text: "Tiles, Accordion, Scrolling and Zones drop from the notch with the new one marked." },
];

const GLYPHS = ["tiles", "accordion", "scrolling", "zones"] as const;

function NoticePicture({ style }: { style: LayoutNoticeStyle }) {
  const glyph = (layout: string, on = false) => <i key={layout} className={`ln-glyph ${layout}${on ? " on" : ""}`}><b /><b /></i>;
  return <span className={`ln-pic ${style}`} aria-hidden="true">
    {style === "bar"
      ? <span className="ln-bar"><span className="ln-dots" /><span className="ln-name">{glyph("tiles", true)}Tiles</span><span className="ln-dots" /></span>
      : <span className="ln-notch" />}
    {style === "drop" && <span className="ln-tab">{glyph("tiles", true)}Tiles</span>}
    {style === "all" && <span className="ln-tab wide">{GLYPHS.map((layout, index) => glyph(layout, index === 0))}</span>}
  </span>;
}

const STAY = { min: 500, max: 5000, step: 100 };
const STAY_SAVE_DELAY = 300;

function StaysFor({ value, onChange }: { value: number; onChange: (stayMs: number) => void }) {
  const [draft, setDraft] = useState<number | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const pending = useRef<number | null>(null);
  const commit = useRef(onChange);
  useEffect(() => { commit.current = onChange; });
  useEffect(() => () => {
    window.clearTimeout(timer.current);
    if (pending.current !== null) commit.current(pending.current);
  }, []);
  const change = (stayMs: number) => {
    setDraft(stayMs);
    pending.current = stayMs;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      pending.current = null;
      setDraft(null);
      commit.current(stayMs);
    }, STAY_SAVE_DELAY);
  };
  return <div className="wp-field ln-stays"><span>Stays for</span>
    <Fader label="Stays for" min={STAY.min} max={STAY.max} step={STAY.step} tick={500} major={1000}
      value={Math.min(STAY.max, Math.max(STAY.min, draft ?? value))} onChange={change} />
  </div>;
}

function LayoutChanges({ value, onChange }: { value: LayoutNoticeSettings; onChange: (next: LayoutNoticeSettings) => void }) {
  const group = useId();
  return (
    <Card id="ws-bar-notice" title="Layout changes"
      tools={<Switch label="Show layout changes" checked={value.enabled} onChange={(enabled) => onChange({ ...value, enabled })} />}>
      <p className="ws-muted">Show the new layout at the notch when a Workspace changes layout.</p>
      {value.enabled && <>
        <fieldset className="wp-field ln-styles" role="radiogroup" aria-label="Style">
          <legend>Style</legend>
          <div className="ln-choices">
            {NOTICE_STYLES.map((style) => <label key={style.value} className="ln-choice">
              <NoticePicture style={style.value} />
              <span><input type="radio" name={group} aria-label={style.label} checked={value.style === style.value}
                onChange={() => onChange({ ...value, style: style.value })} />{style.label}</span>
            </label>)}
          </div>
          <small className="ws-muted">{NOTICE_STYLES.find((style) => style.value === value.style)?.text}</small>
        </fieldset>
      </>}
      <div hidden={!value.enabled}><StaysFor value={value.stayMs} onChange={(stayMs) => onChange({ ...value, stayMs })} /></div>
    </Card>
  );
}

const RULES: { kind: keyof BarPresetRules; label: string }[] = [
  { kind: "notched", label: "Built-in with a notch" },
  { kind: "builtin", label: "Built-in" },
  { kind: "external", label: "External" },
  { kind: "ultrawide", label: "Ultrawide (21:9 or wider)" },
];

/** The side an Outer side bar takes: away from the displays beside this one. */
function outerSide(display: BarDisplayStatus, all: BarDisplayStatus[]): "left" | "right" {
  const area = display.area!;
  const centre = area.x + area.width / 2;
  const beside = all.filter((other) => other.id !== display.id && other.area
    && Math.min(other.area.y + other.area.height, area.y + area.height) > Math.max(other.area.y, area.y));
  const toLeft = beside.some((other) => other.area!.x + other.area!.width / 2 < centre);
  const toRight = beside.some((other) => other.area!.x + other.area!.width / 2 > centre);
  return toLeft && !toRight ? "right" : "left";
}

/** The displays as they are arranged, each named with the preset it shows and its bars drawn. */
function Arrangement({ displays, presets }: { displays: BarDisplayStatus[]; presets: BarPresetSummary[] }) {
  const placed = displays.filter((display) => display.area);
  if (placed.length === 0) return null;
  const left = Math.min(...placed.map((display) => display.area!.x));
  const top = Math.min(...placed.map((display) => display.area!.y));
  const width = Math.max(...placed.map((display) => display.area!.x + display.area!.width)) - left;
  const height = Math.max(...placed.map((display) => display.area!.y + display.area!.height)) - top;
  const percent = (value: number, of: number) => `${(value / of) * 100}%`;
  return (
    <ul className="wp-bar-arrangement" aria-label="Arrangement" style={{ aspectRatio: `${width} / ${height}` }}>
      {placed.map((display) => {
        const area = display.area!;
        const shown = presets.find((preset) => preset.id === display.showing);
        return <li key={display.id} style={{ left: percent(area.x - left, width), top: percent(area.y - top, height),
          width: percent(area.width, width), height: percent(area.height, height) }}>
          {shown?.bars?.map((bar, index) => <i key={index} className={`wp-bar-mark ${bar.length}`}
            data-edge={bar.edge === "outer" ? outerSide(display, placed) : bar.edge} aria-hidden="true" />)}
          <b>{display.name}</b>{shown && <span>{shown.name}</span>}
        </li>;
      })}
    </ul>
  );
}

function PresetChip({ preset, change }: { preset: BarPresetSummary; change: (request: NonNullable<BarSettingsRequest["presetFile"]>) => void }) {
  const [name, setName] = useState<string | null>(null);
  if (name !== null) {
    return <li>
      <form className="wp-bar-rename" onSubmit={(event) => { event.preventDefault(); if (name.trim()) change({ action: "rename", id: preset.id, name: name.trim() }); setName(null); }}>
        <input aria-label={`New name for ${preset.name}`} value={name} autoFocus onChange={(event) => setName(event.currentTarget.value)} />
        <button type="submit" className="btn sm" disabled={!name.trim()}>Save</button>
        <button type="button" className="btn sm" onClick={() => setName(null)}>Cancel</button>
      </form>
    </li>;
  }
  return <li>
    {preset.name}{preset.builtIn && <span className="badge">Built-in</span>}
    <button type="button" className="btn sm" aria-label={`Duplicate ${preset.name}`} onClick={() => change({ action: "duplicate", id: preset.id })}>Duplicate</button>
    {!preset.builtIn && <>
      <button type="button" className="btn sm" aria-label={`Rename ${preset.name}`} onClick={() => setName(preset.name)}>Rename</button>
      <button type="button" className="btn sm" aria-label={`Delete ${preset.name}`} onClick={() => change({ action: "delete", id: preset.id })}>Delete</button>
      {(preset.overridden?.length ?? 0) > 0 && <button type="button" className="btn sm" aria-label={`Reset all capsules in ${preset.name} to shared`}
        onClick={() => change({ action: "resetCapsule", id: preset.id })}>Reset all</button>}
    </>}
  </li>;
}

function BarPresets({ presets, problems, displays, rules, choose, changeRules, changeFile }: {
  presets: BarPresetSummary[];
  problems: PresetProblem[];
  displays: BarDisplayStatus[];
  rules?: BarPresetRules;
  choose: (display: string, preset: string) => void;
  changeRules: (rules: BarPresetRules) => void;
  changeFile: (request: NonNullable<BarSettingsRequest["presetFile"]>) => void;
}) {
  const options = [{ value: "", label: "Follow rule" }, ...presets.map((preset) => ({ value: preset.id, label: preset.name }))];
  const [every, setEvery] = useState(false);
  const [trying, setTrying] = useState(presets[0]?.id ?? "");
  // With Every display, a preset chosen for one display goes to them all.
  const pick = (id: string, preset: string) => {
    for (const display of every ? displays : displays.filter((display) => display.id === id)) choose(display.id, preset);
  };
  return (
    <Card id="ws-bar-presets" title="Bar presets">
      <p className="ws-muted">Each display uses a preset. Add your own as files in the presets folder in the config folder.</p>
      {displays.length > 0 && <>
        <Arrangement displays={displays} presets={presets} />
        {displays.length > 1 && <fieldset className="wp-field ln-styles" role="radiogroup" aria-label="Apply a preset to">
          {[{ value: false, label: "Only this display" }, { value: true, label: "Every display" }].map((option) =>
            <label key={option.label} className="ln-style">
              <input type="radio" name="wp-bar-scope" checked={every === option.value} onChange={() => setEvery(option.value)} />
              <span>{option.label}</span>
            </label>)}
        </fieldset>}
        <ul className="wp-bar-displays" aria-label="Displays">
          {displays.map((display) => <li key={display.id}>
            <span className="wp-bar-display-name">{display.name}
              {display.showing && <span className="ws-muted">Showing {presets.find((preset) => preset.id === display.showing)?.name ?? display.showing}</span>}
              {display.fallback && <span className="notice warn" role="status"><Icon name="info" /><span>{display.fallback}</span></span>}
              {(display.used ?? []).some((id) => presets.some((preset) => preset.id === id)) && <span className="wp-bar-used" role="group" aria-label={`Used before on ${display.name}`}>
                <span className="ws-muted">Used before</span>
                {(display.used ?? []).flatMap((id) => presets.filter((preset) => preset.id === id)).map((preset) =>
                  <button key={preset.id} type="button" className="btn sm" onClick={() => pick(display.id, preset.id)}>{preset.name}</button>)}
              </span>}
            </span>
            <Dropdown label={`Bar preset on ${display.name}`} className="fit" options={options}
              value={display.preset && presets.some((preset) => preset.id === display.preset) ? display.preset : ""}
              onChange={(preset) => pick(display.id, preset)} />
          </li>)}
        </ul>
        {displays.length > 1 && presets.length > 0 && <div className="wp-bar-try">
          <Dropdown label="Preset to try" className="fit" options={options.slice(1)} value={trying} onChange={setTrying} />
          <button type="button" className="btn sm" disabled={!trying}
            onClick={() => { for (const display of displays) choose(display.id, trying); }}>Try on every display</button>
        </div>}
      </>}
      {rules && <>
        <h4 className="wp-bar-rules-title">Rules</h4>
        <ul className="wp-bar-displays" aria-label="Rules">
          {RULES.map(({ kind, label }) => <li key={kind}>
            <span>{label}</span>
            <Dropdown label={`Preset for ${label}`} className="fit" options={options.slice(1)} value={rules[kind]}
              onChange={(preset) => changeRules({ ...rules, [kind]: preset })} />
          </li>)}
        </ul>
      </>}
      {problems.map((problem) => <p key={problem.file} className="notice warn" role="status">
        <Icon name="info" /><span>Nimble skipped <b>presets/{problem.file}</b>: {problem.message}</span>
      </p>)}
      <ul className="wp-bar-presets" aria-label="Bar presets">
        {presets.map((preset) => <PresetChip key={preset.id} preset={preset} change={changeFile} />)}
      </ul>
    </Card>
  );
}

/** Today's capsules under the IDs presets use. Only AI usage reaches the network. */
const CAPSULES = WIDGETS.map(({ id, label }) => ({ id: id === "ai" ? "aiUsage" : id, label, network: id === "ai" }));

type CapsuleFilter = "all" | "used" | "overridden" | "network";

const CAPSULE_FILTERS: { value: CapsuleFilter; label: string }[] = [
  { value: "all", label: "All" },
  { value: "used", label: "In a preset" },
  { value: "overridden", label: "Overridden only" },
  { value: "network", label: "Uses the network" },
];

const AI_DISPLAYS = [{ value: "byProvider", label: "By provider" }, { value: "lowest", label: "Lowest balance" }];
const AI_INTERVALS = [1, 2, 5, 10, 15, 30].map((minutes) => ({ value: String(minutes), label: `${minutes} min` }));

/** AI usage display settings for every preset, or over them for one of your presets. */
function AiUsageCapsule({ presets, shared, save }: {
  presets: BarPresetSummary[];
  shared: Record<string, unknown>;
  save: (request: BarSettingsRequest) => void;
}) {
  const custom = presets.filter((preset) => !preset.builtIn);
  const [scope, setScope] = useState("");
  const { accounts } = aiUsageSettings(useSyncExternalStore(subscribeSettings, () => setting("aiUsage")));
  const shownIds = Array.isArray(shared.accounts) ? shared.accounts.filter((id): id is string => typeof id === "string") : accounts.map((account) => account.id);
  const set = (settings: Record<string, unknown>) => void save(scope
    ? { presetFile: { action: "setCapsule", id: scope, capsule: "aiUsage", settings } }
    : { shared: { capsule: "aiUsage", settings } });
  return (
    <div className="wp-bar-capsule-settings" role="group" aria-label="AI usage settings">
      <Dropdown label="Change AI usage for" className="fit" value={scope} onChange={setScope}
        options={[{ value: "", label: "Shared defaults" }, ...custom.map((preset) => ({ value: preset.id, label: `This preset: ${preset.name}` }))]} />
      <Dropdown label="AI usage display" className="fit" options={AI_DISPLAYS}
        value={typeof shared.display === "string" ? shared.display : "byProvider"} onChange={(display) => set({ display })} />
      <Dropdown label="AI usage check interval" className="fit" options={AI_INTERVALS}
        value={String(typeof shared.intervalMinutes === "number" ? shared.intervalMinutes : 5)} onChange={(minutes) => set({ intervalMinutes: Number(minutes) })} />
      {!scope && Object.keys(shared).length > 0 && <button type="button" className="btn sm" onClick={() => void save({ shared: { capsule: "aiUsage", settings: null } })}>Reset all</button>}
      {accounts.length > 1 && <fieldset className="wp-bar-accounts" aria-label="Accounts AI usage shows">
        {accounts.map((account) => <label key={account.id}>
          <input type="checkbox" checked={shownIds.includes(account.id)}
            onChange={(event) => set({ accounts: event.currentTarget.checked
              ? accounts.filter((other) => other.id === account.id || shownIds.includes(other.id)).map((other) => other.id)
              : shownIds.filter((id) => id !== account.id) })} />
          <span>{accountName(account)}</span>
        </label>)}
      </fieldset>}
      <p className="ws-muted">Adding, removing and signing in to accounts applies to every preset.</p>
    </div>
  );
}

function CapsuleCatalogue({ presets, changeFile, shared, save }: {
  presets: BarPresetSummary[];
  changeFile: (request: NonNullable<BarSettingsRequest["presetFile"]>) => void;
  shared: Record<string, Record<string, unknown>>;
  save: (request: BarSettingsRequest) => void;
}) {
  const [text, setText] = useState("");
  const [filter, setFilter] = useState<CapsuleFilter>("all");
  const query = text.trim().toLowerCase();
  const uses = (id: string) => presets.filter((preset) => preset.capsules?.includes(id)).length;
  const overrides = (id: string) => presets.filter((preset) => preset.overridden?.includes(id));
  const matches: Record<CapsuleFilter, (capsule: (typeof CAPSULES)[number]) => boolean> = {
    all: () => true,
    used: (capsule) => uses(capsule.id) > 0,
    overridden: (capsule) => overrides(capsule.id).length > 0,
    network: (capsule) => capsule.network,
  };
  const shown = CAPSULES.filter((capsule) => capsule.label.toLowerCase().includes(query) && matches[filter](capsule));
  return (
    <Card id="ws-bar-capsules" title="Capsules">
      <label className="search wp-bar-capsule-search">
        <Icon name="search" />
        <input type="search" aria-label="Search capsules" placeholder="Search capsules" value={text} onChange={(event) => setText(event.currentTarget.value)} />
      </label>
      <div className="wp-bar-filters" role="group" aria-label="Show capsules">
        {CAPSULE_FILTERS.map((option) => <button key={option.value} type="button" className="btn sm" aria-pressed={filter === option.value}
          onClick={() => setFilter(option.value)}>{option.label}</button>)}
      </div>
      <ul className="wp-bar-displays" aria-label="Capsules">
        {shown.map((capsule) => {
          const count = uses(capsule.id);
          return <li key={capsule.id}>
            <span>{capsule.label}{capsule.network && <span className="badge">Uses the network</span>}</span>
            <span className="ws-muted">In {count} {count === 1 ? "preset" : "presets"}
              {overrides(capsule.id).length > 0 && <> · Overridden in {overrides(capsule.id).map((preset) => preset.name).join(", ")}</>}
              {overrides(capsule.id).filter((preset) => !preset.builtIn).map((preset) =>
                <button key={preset.id} type="button" className="btn sm" aria-label={`Reset ${capsule.label} in ${preset.name} to shared`}
                  onClick={() => changeFile({ action: "resetCapsule", id: preset.id, capsule: capsule.id })}>Reset to shared</button>)}</span>
            {capsule.id === "aiUsage" && <AiUsageCapsule presets={presets} shared={shared.aiUsage ?? {}} save={save} />}
          </li>;
        })}
      </ul>
      {shown.length === 0 && <p className="ws-muted">{query ? <>No capsule matches “{text.trim()}”.</> : "No capsule matches this filter."}</p>}
    </Card>
  );
}

export default function BarPage({ bar, saveStatus, notched, readings, workspaces }: {
  bar: BarSettings;
  saveStatus: ReactNode;
  notched: boolean;
  readings: string[];
  workspaces: BarNumbers;
}) {
  const menuBar = hasMenuBar(useHost());
  const [editing, setEditing] = useState(false);
  const { status, look, save } = bar;
  const on = status?.enabled ?? false;
  const presets = status?.presets?.length ? status.presets : [{ name: look.name, readOnly: look.readOnly, values: storedPreset(DEFAULT_PRESET) }];
  return (
    <div className="wp-page">
      <PageHead title="Workspace bar" scope="Every display" saveStatus={saveStatus}
        sub={!status ? "Loading…" : on ? "On every display. Tiled windows leave room for it." : "Off. Windows use the full height of each display."}
        tools={<label className="ws-toggle wp-head-switch">
          <span aria-hidden="true">{on ? "On" : "Off"}</span>
          <Switch label="Show the Workspace bar" checked={on} disabled={!status} onChange={(enabled) => void save({ enabled })} />
        </label>} />
      <section className={`wp-bar-hero${status && !on ? " off" : ""}`} aria-label="Preview">
        <BarPreview values={look.values} notched={notched} readings={readings} workspaces={workspaces} />
        {status && !on && <span className="wp-bar-off">The Workspace bar is off</span>}
        {on && <div className="wp-bar-hero-tools">
          <span className="wp-bar-look-name">{look.name}{look.readOnly && <span className="badge">Read-only</span>}</span>
          <button type="button" className="btn sm" onClick={() => setEditing(true)}><Icon name="edit" />Customise…</button>
        </div>}
      </section>
      {menuBar && status && !status.menuBarAutoHide && <p className="notice info wp-bar-menu">
        <Icon name="info" />
        <span>To make room for the Workspace bar, set <b>Automatically hide and show the menu bar</b> to <b>Always</b> in System Settings.</span>
        <button type="button" className="btn sm" onClick={() => void save({ openMenuBarSettings: true })}>Open System Settings</button>
      </p>}
      <div className="wp-columns">
        <div className="wp-col">
          {on && status && <LayoutChanges value={status.layoutNotice ?? DEFAULT_LAYOUT_NOTICE} onChange={(layoutNotice) => void save({ layoutNotice })} />}
        </div>
        <div className="wp-col">
          <AiUsageChoices />
        </div>
      </div>
      {on && status?.barPresets && <BarPresets presets={status.barPresets} problems={status.presetProblems ?? []}
        displays={status.displays} rules={status.rules} choose={(id, preset) => void save({ display: { id, preset } })}
        changeRules={(rules) => void save({ rules })} changeFile={(presetFile) => void save({ presetFile })} />}
      {on && status?.barPresets && <CapsuleCatalogue presets={status.barPresets} changeFile={(presetFile) => void save({ presetFile })}
        shared={status.shared ?? {}} save={(request) => void save(request)} />}
      {editing && <EditLook look={look} presets={presets} notched={notched} readings={readings} workspaces={workspaces} save={save}
        onClose={() => setEditing(false)} />}
    </div>
  );
}
