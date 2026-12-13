import { useEffect, useId, useRef, useState, useSyncExternalStore, type ReactNode } from "react";
import { Fader, Switch } from "../app/controls";
import { hasMenuBar, useHost } from "../app/platform";
import { AiUsageChoices } from "../bar/AiUsageAccounts";
import { accountName, aiUsageSettings } from "../bar/aiAccounts";
import { setting, subscribeSettings } from "../runtime/settingStore";
import Dropdown from "../app/Dropdown";
import type { BarDisplayStatus, BarEdge, BarLength, BarSettingsRequest, BarPresetSummary, LayoutNoticeSettings, LayoutNoticeStyle, PresetBar } from "../bar/api";
import type { BarNumbers } from "../bar/BarPreview";
import { Field } from "../bar/EditLook";
import { Icon } from "../app/icons";
import { DEFAULT_LAYOUT_NOTICE } from "../bar/notice/layoutNotice";
import { PRESET_SECTIONS, presetValues, storedPreset, type PresetValues } from "../bar/preset";
import { WIDGETS } from "../bar/widgets";
import { Card, PageHead } from "./PageParts";
import { DisplayDetails, DisplayRules, DisplaysOverview, UsedBefore } from "./BarDisplays";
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

/** The Displays overview, the selected display's details beside the display
    rules, and the displays used before. */
function PresetsPage({ status, presets, save }: {
  status: NonNullable<BarSettings["status"]>;
  presets: BarPresetSummary[];
  save: (request: BarSettingsRequest) => void;
}) {
  const displays = status.displays;
  const main = displays.find((display) => display.main) ?? displays[0];
  const [chosen, setChosen] = useState<string | null>(null);
  const selected = displays.find((display) => display.id === chosen) ?? main;
  const [trial, setTrial] = useState<string | null>(null);
  const [every, setEvery] = useState(false);
  const shownPreset = (display: BarDisplayStatus) => trial && (every || display.id === selected?.id) ? trial : display.showing ?? display.preset;
  return <>
    <DisplaysOverview displays={displays} presets={presets} kept={(status.keptDisplays ?? []).map((display) => display.name)} selected={selected?.id ?? null}
      onSelect={(id) => { setChosen(id); setTrial(null); }} shownPreset={shownPreset} trial={trial} />
    {status.presetProblems?.map((problem) => <p key={problem.file} className="notice warn" role="status">
      <Icon name="info" /><span>Nimble skipped <b>presets/{problem.file}</b>: {problem.message}</span>
    </p>)}
    <div className="wp-split">
      {selected && <DisplayDetails display={selected} presets={presets} rules={status.rules} trial={trial} every={every}
        onTry={setTrial} onEvery={setEvery} onCancel={() => setTrial(null)}
        onFollow={() => save({ display: { id: selected.id, preset: "" } })}
        onChoose={(preset) => { save({ display: { id: selected.id, preset } }); setTrial(null); }}
        onUse={(preset) => {
          const kind = selected.kind ?? (selected.notched ? "notched" : "external");
          if (status.rules) save({ rules: { ...status.rules, [kind]: preset } });
          if (selected.preset) save({ display: { id: selected.id, preset: "" } });
          setTrial(null);
        }} />}
      {status.rules && <DisplayRules rules={status.rules} presets={presets} change={(rules) => save({ rules })} />}
    </div>
    <UsedBefore kept={status.keptDisplays ?? []} presets={presets}
      choose={(id, preset) => save({ display: { id, preset } })} />
    <ul className="wp-bar-presets" aria-label="Bar presets">
      {presets.map((preset) => <PresetChip key={preset.id} preset={preset} change={(presetFile) => save({ presetFile })} />)}
    </ul>
  </>;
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

/**
 * AI usage display settings for every preset, or for one of your presets: display
 * mode, check interval and the accounts its bars show. Accounts and sign-ins stay global.
 */
function AiUsageCapsule({ presets, shared, save }: {
  presets: BarPresetSummary[];
  shared: Record<string, unknown>;
  save: (request: BarSettingsRequest) => void;
}) {
  const custom = presets.filter((preset) => !preset.builtIn);
  const [scope, setScope] = useState("");
  const { accounts } = aiUsageSettings(useSyncExternalStore(subscribeSettings, () => setting("aiUsage")));
  const own = presets.find((preset) => preset.id === scope)?.overrides?.aiUsage ?? {};
  // The values this scope shows: the shared ones, with the preset's own on top.
  const values = scope ? { ...shared, ...own } : shared;
  const interval = typeof values.intervalMinutes === "number" ? values.intervalMinutes : 5;
  const shownIds = Array.isArray(values.accounts) ? values.accounts.filter((id): id is string => typeof id === "string") : accounts.map((account) => account.id);
  const set = (settings: Record<string, unknown>) => void save(scope
    ? { presetFile: { action: "setCapsule", id: scope, capsule: "aiUsage", settings } }
    : { shared: { capsule: "aiUsage", settings } });
  const mark = (field: string) => scope && field in own ? <span className="badge">This preset</span> : null;
  return (
    <div className="wp-bar-capsule-settings" role="group" aria-label="AI usage settings">
      <Dropdown label="Change AI usage for" className="fit" value={scope} onChange={setScope}
        options={[{ value: "", label: "Shared defaults" }, ...custom.map((preset) => ({ value: preset.id, label: `This preset: ${preset.name}` }))]} />
      <Dropdown label="AI usage display" className="fit" options={AI_DISPLAYS}
        value={typeof values.display === "string" ? values.display : "byProvider"} onChange={(display) => set({ display })} />
      {mark("display")}
      <Dropdown label="AI usage check interval" className="fit" options={AI_INTERVALS}
        value={String(interval)} onChange={(minutes) => set({ intervalMinutes: Number(minutes) })} />
      {mark("intervalMinutes")}
      {!scope && Object.keys(shared).length > 0 && <button type="button" className="btn sm" onClick={() => void save({ shared: { capsule: "aiUsage", settings: null } })}>Reset all</button>}
      {accounts.length > 1 && <fieldset className="wp-bar-accounts" aria-label="Accounts AI usage shows">
        {accounts.map((account) => <label key={account.id}>
          <input type="checkbox" checked={shownIds.includes(account.id)}
            onChange={(event) => set({ accounts: event.currentTarget.checked
              ? accounts.filter((other) => other.id === account.id || shownIds.includes(other.id)).map((other) => other.id)
              : shownIds.filter((id) => id !== account.id) })} />
          <span>{accountName(account)}</span>
        </label>)}
        {mark("accounts")}
      </fieldset>}
      <p className="ws-muted">{scope
        ? "AI usage is checked once, at the shortest interval among the bars showing it. Adding, removing and signing in to accounts applies to every preset."
        : "Adding, removing and signing in to accounts applies to every preset."}</p>
    </div>
  );
}

const EDGES: { value: BarEdge; label: string }[] = [
  { value: "top", label: "Top" }, { value: "bottom", label: "Bottom" }, { value: "left", label: "Left" },
  { value: "right", label: "Right" }, { value: "outer", label: "Outer side" },
];
const LENGTHS: { value: BarLength; label: string }[] = [
  { value: "floating", label: "Floating" }, { value: "full", label: "Full length" },
  { value: "islands", label: "Islands" }, { value: "fit", label: "Fit to content" },
];
const ZONES = ["start", "centre", "end"] as const;
/** The drag type for a capsule moved between zones; Move to does the same from the keyboard. */
const CAPSULE_DRAG = "application/x-nimble-capsule";
type Zone = (typeof ZONES)[number];

function zoneName(edge: BarEdge, zone: Zone) {
  const side = edge === "left" || edge === "right" || edge === "outer";
  return { start: side ? "Top" : "Left", centre: side ? "Middle" : "Centre", end: side ? "Bottom" : "Right" }[zone];
}

/** Whether a bar on `edge` would clash with `other`: the same edge, or Outer side beside Left or Right, which it lands on. */
function clashes(edge: BarEdge, other: BarEdge) {
  const side = (value: BarEdge) => value === "left" || value === "right";
  return edge === other || (edge === "outer" && side(other)) || (other === "outer" && side(edge));
}

const capsuleName = (id: string) => CAPSULES.find((capsule) => capsule.id === id)?.label ?? id;
const edgeName = (edge: BarEdge) => EDGES.find((option) => option.value === edge)?.label ?? edge;

const STYLE_SECTIONS = [
  { title: "Glass and type", fields: PRESET_SECTIONS.filter((section) => section.title === "Glass" || section.title === "Type").flatMap((section) => section.fields) },
  { title: "Motion", fields: PRESET_SECTIONS.find((section) => section.title === "Motion")?.fields ?? [] },
];
const STYLE_DELAY = 300;

/** A custom preset's glass, type and motion, saved a moment after the last change. */
function PresetStyle({ preset, changeFile }: {
  preset: BarPresetSummary;
  changeFile: (request: NonNullable<BarSettingsRequest["presetFile"]>) => void;
}) {
  const [values, setValues] = useState<PresetValues>(() => presetValues(preset.style));
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const edit = <K extends keyof PresetValues>(key: K, value: PresetValues[K]) => {
    const next = { ...values, [key]: value };
    setValues(next);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => changeFile({ action: "setStyle", id: preset.id, style: storedPreset(next) }), STYLE_DELAY);
  };
  return <>
    {STYLE_SECTIONS.map((section) => <details key={section.title} className="wp-bar-style">
      <summary>{section.title}</summary>
      <div className="set-list">
        {section.fields.map((field) => <Field key={field.key} field={field} values={values} locked={undefined} onChange={edit}
          idPrefix={`wp-bar-${preset.id}`} />)}
      </div>
    </details>)}
  </>;
}

/** Arranges one custom preset's bars: where each sits, and which capsules go in which zone. */
function PresetEditor({ presets, changeFile }: {
  presets: BarPresetSummary[];
  changeFile: (request: NonNullable<BarSettingsRequest["presetFile"]>) => void;
}) {
  const custom = presets.filter((preset) => !preset.builtIn);
  const [id, setId] = useState(custom[0]?.id ?? "");
  const preset = custom.find((entry) => entry.id === id) ?? custom[0];
  if (!preset) {
    return <Card id="ws-bar-editor" title="Edit a preset">
      <p className="ws-muted">Built-in presets are read-only. Duplicate one to change its bars and capsules.</p>
    </Card>;
  }
  const bars = preset.bars ?? [];
  const setBars = (next: PresetBar[]) => changeFile({ action: "setBars", id: preset.id, bars: next });
  const without = (capsule: string) => bars.map((bar) => ({ ...bar, start: (bar.start ?? []).filter((other) => other !== capsule),
    centre: (bar.centre ?? []).filter((other) => other !== capsule), end: (bar.end ?? []).filter((other) => other !== capsule) }));
  const moveTo = (capsule: string, target: string) => {
    const next = without(capsule);
    if (target) {
      const [index, zone] = target.split(":") as [string, Zone];
      const bar = next[Number(index)];
      if (bar) bar[zone] = [...(bar[zone] ?? []), capsule];
    }
    setBars(next);
  };
  const places = bars.flatMap((bar, index) => ZONES.map((zone) => ({ value: `${index}:${zone}`, label: `${edgeName(bar.edge)} bar · ${zoneName(bar.edge, zone)}` })));
  const used = bars.flatMap((bar) => [...(bar.start ?? []), ...(bar.centre ?? []), ...(bar.end ?? [])]);
  const unused = CAPSULES.filter((capsule) => !used.includes(capsule.id));
  const freeEdge = (["top", "bottom", "left", "right"] as const).find((edge) => !bars.some((bar) => clashes(edge, bar.edge)));
  const change = (index: number, update: Partial<PresetBar>) => setBars(bars.map((bar, at) => at === index ? { ...bar, ...update } : bar));
  return (
    <Card id="ws-bar-editor" title="Edit a preset">
      {custom.length > 1 && <Dropdown label="Preset to edit" className="fit" value={preset.id} onChange={setId}
        options={custom.map((entry) => ({ value: entry.id, label: entry.name }))} />}
      <div className="wp-bar-editor" role="group" aria-label={`Bars in ${preset.name}`}>
        {bars.map((bar, index) => <section key={`${bar.edge}-${index}`} className="wp-bar-editor-bar" data-edge={bar.edge} aria-label={`${edgeName(bar.edge)} bar`}>
          <div className="wp-bar-editor-head">
            <Dropdown label={`Edge of bar ${index + 1}`} className="fit" value={bar.edge}
              options={EDGES.filter((option) => option.value === bar.edge || !bars.some((other, at) => at !== index && clashes(option.value, other.edge)))}
              onChange={(edge) => change(index, { edge: edge as BarEdge })} />
            <Dropdown label={`Length of bar ${index + 1}`} className="fit" value={bar.length} options={LENGTHS}
              onChange={(length) => change(index, { length: length as BarLength })} />
            {bars.length > 1 && <button type="button" className="btn sm" onClick={() => setBars(bars.filter((_, at) => at !== index))}>Remove bar</button>}
          </div>
          <div className="wp-bar-zones">
            {ZONES.map((zone) => <ul key={zone} className="wp-bar-zone" aria-label={`${edgeName(bar.edge)} bar · ${zoneName(bar.edge, zone)}`}
              onDragOver={(event) => { if (event.dataTransfer.types.includes(CAPSULE_DRAG)) event.preventDefault(); }}
              onDrop={(event) => { const capsule = event.dataTransfer.getData(CAPSULE_DRAG); if (capsule) { event.preventDefault(); moveTo(capsule, `${index}:${zone}`); } }}>
              <li className="ws-muted">{zoneName(bar.edge, zone)}</li>
              {(bar[zone] ?? []).map((capsule) => <li key={capsule} draggable
                onDragStart={(event) => { event.dataTransfer.setData(CAPSULE_DRAG, capsule); event.dataTransfer.effectAllowed = "move"; }}>
                <span>{capsuleName(capsule)}</span>
                <Dropdown label={`Move ${capsuleName(capsule)} to`} className="fit" value={`${index}:${zone}`}
                  options={[...places, { value: "", label: "Remove from preset" }]} onChange={(target) => moveTo(capsule, target)} />
              </li>)}
            </ul>)}
          </div>
        </section>)}
      </div>
      <div className="wp-bar-try">
        {unused.length > 0 && bars.length > 0 && <Dropdown label="Add a capsule" className="fit" value=""
          options={[{ value: "", label: "Add a capsule…" }, ...unused.map((capsule) => ({ value: capsule.id, label: capsule.label }))]}
          onChange={(capsule) => { if (capsule) moveTo(capsule, `0:end`); }} />}
        <button type="button" className="btn sm" disabled={!freeEdge}
          onClick={() => freeEdge && setBars([...bars, { edge: freeEdge, length: "floating" }])}><Icon name="plus" />Bar</button>
      </div>
      <PresetStyle key={preset.id} preset={preset} changeFile={changeFile} />
    </Card>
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

export default function BarPage({ bar, saveStatus }: {
  bar: BarSettings;
  saveStatus: ReactNode;
  notched: boolean;
  readings: string[];
  workspaces: BarNumbers;
}) {
  const menuBar = hasMenuBar(useHost());
  const { status, save } = bar;
  const on = status?.enabled ?? false;
  return (
    <div className="wp-page">
      <PageHead title="Workspace bar" saveStatus={saveStatus}
        sub={!status ? "Loading…" : on ? "Select a display to choose its preset. Tiled windows leave room for the bar." : "Off. Windows use the full height of each display."}
        tools={<>
          {on && status?.barPresets && <button type="button" className="btn sm"
            onClick={() => void save({ presetFile: { action: "duplicate", id: "floating-bar" } })}><Icon name="plus" />New preset</button>}
          <label className="ws-toggle wp-head-switch">
            <span aria-hidden="true">{on ? "On" : "Off"}</span>
            <Switch label="Show the Workspace bar" checked={on} disabled={!status} onChange={(enabled) => void save({ enabled })} />
          </label>
        </>} />
      {menuBar && status && !status.menuBarAutoHide && <p className="notice info wp-bar-menu">
        <Icon name="info" />
        <span>To make room for the Workspace bar, set <b>Automatically hide and show the menu bar</b> to <b>Always</b> in System Settings.</span>
        <button type="button" className="btn sm" onClick={() => void save({ openMenuBarSettings: true })}>Open System Settings</button>
      </p>}
      {on && status?.barPresets && <PresetsPage status={status} presets={status.barPresets} save={(request) => void save(request)} />}
      {on && status?.barPresets && <PresetEditor presets={status.barPresets} changeFile={(presetFile) => void save({ presetFile })} />}
      {on && status?.barPresets && <CapsuleCatalogue presets={status.barPresets} changeFile={(presetFile) => void save({ presetFile })}
        shared={status.shared ?? {}} save={(request) => void save(request)} />}
      {on && status && <AiUsageChoices />}
      {on && status && <LayoutChanges value={status.layoutNotice ?? DEFAULT_LAYOUT_NOTICE} onChange={(layoutNotice) => void save({ layoutNotice })} />}
    </div>
  );
}
