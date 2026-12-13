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
import { DisplayDetails, DisplayRules, DisplaysOverview, PresetPreview, ScopeDialog, UsedBefore } from "./BarDisplays";
import type { BarSettings } from "./useBarSettings";
import { CAPSULE_ICON } from "./capsuleIcons";
import type { BarSample } from "./BarDrawing";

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

function PresetChip({ preset, change, onOpen, onDuplicate }: { preset: BarPresetSummary; change: (request: NonNullable<BarSettingsRequest["presetFile"]>) => void; onOpen: () => void; onDuplicate: () => void }) {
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
    <button type="button" className="btn sm" aria-label={`${preset.builtIn ? "View" : "Edit"} ${preset.name}`} onClick={onOpen}>{preset.builtIn ? "View" : "Edit"}</button>
    <button type="button" className="btn sm" aria-label={`Duplicate ${preset.name}`} onClick={onDuplicate}>Duplicate</button>
    {!preset.builtIn && <>
      <button type="button" className="btn sm" aria-label={`Rename ${preset.name}`} onClick={() => setName(preset.name)}>Rename</button>
      <button type="button" className="btn sm" aria-label={`Delete ${preset.name}`} onClick={() => change({ action: "delete", id: preset.id })}>Delete</button>
      {(preset.overridden?.length ?? 0) > 0 && <button type="button" className="btn sm" aria-label={`Reset all capsules in ${preset.name} to shared`}
        onClick={() => change({ action: "resetCapsule", id: preset.id })}>Reset all</button>}
    </>}
  </li>;
}

type Scope = "every" | "only";

/** The Displays overview, the selected display's details beside the display
    rules, and the displays used before. */
function PresetsPage({ status, presets, sample, save, onOpen, onDuplicate, onUse }: {
  sample: BarSample;
  status: NonNullable<BarSettings["status"]>;
  presets: BarPresetSummary[];
  save: (request: BarSettingsRequest) => void;
  onOpen: (id: string, display?: string) => void;
  onDuplicate: (id: string, display?: string) => void;
  onUse: (display: BarDisplayStatus, preset: string, scope: Scope) => void;
}) {
  const displays = status.displays;
  const main = displays.find((display) => display.main) ?? displays[0];
  const [chosen, setChosen] = useState<string | null>(null);
  const selected = displays.find((display) => display.id === chosen) ?? main;
  const [trial, setTrial] = useState<string | null>(null);
  const [every, setEvery] = useState(false);
  // Escape ends a tried preset, as Cancel does, once no dialog is open: an open dialog closes first.
  useEffect(() => {
    if (!trial) return;
    const cancel = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !event.defaultPrevented && !document.querySelector('[role="dialog"]')) setTrial(null);
    };
    window.addEventListener("keydown", cancel);
    return () => window.removeEventListener("keydown", cancel);
  }, [trial]);
  const shownPreset = (display: BarDisplayStatus) => trial && (every || display.id === selected?.id) ? trial : display.showing ?? display.preset;
  return <>
    <DisplaysOverview displays={displays} presets={presets} kept={(status.keptDisplays ?? []).filter((display) => display.builtIn).map((display) => display.name)} selected={selected?.id ?? null}
      onSelect={(id) => { setChosen(id); setTrial(null); }} shownPreset={shownPreset} trial={trial} sample={sample} />
    {status.presetProblems?.map((problem) => <p key={problem.file} className="notice warn" role="status">
      <Icon name="info" /><span>Nimble skipped <b>presets/{problem.file}</b>: {problem.message}</span>
    </p>)}
    <div className="wp-split">
      {selected && <DisplayDetails display={selected} presets={presets} rules={status.rules} trial={trial} every={every}
        onTry={(id) => setTrial((current) => current === id ? null : id)} onEvery={setEvery} onCancel={() => setTrial(null)} onOpen={(id) => onOpen(id, selected.id)}
        onDuplicate={(id) => onDuplicate(id, selected.id)}
        onFollow={() => save({ display: { id: selected.id, preset: "" } })}
        onChoose={(preset) => { onUse(selected, preset, "only"); setTrial(null); }}
        onUse={(preset) => { onUse(selected, preset, "every"); setTrial(null); }} />}
      {status.rules && <DisplayRules rules={status.rules} presets={presets} change={(rules) => save({ rules })} />}
    </div>
    <UsedBefore kept={status.keptDisplays ?? []} presets={presets} rules={status.rules}
      choose={(id, preset) => save({ display: { id, preset } })} />
    <ul className="wp-bar-presets" aria-label="Bar presets">
      {presets.map((preset) => <PresetChip key={preset.id} preset={preset} change={(presetFile) => save({ presetFile })}
        onOpen={() => onOpen(preset.id, selected?.id)} onDuplicate={() => onDuplicate(preset.id, selected?.id)} />)}
    </ul>
  </>;
}

const CATEGORIES = ["Essentials", "System", "Work"] as const;
type Category = (typeof CATEGORIES)[number];
const CATEGORY: Record<string, Category> = {
  frontApp: "Essentials", workspaces: "Essentials", clock: "Essentials", focus: "Essentials",
  cpu: "System", memory: "System", battery: "System", volume: "System", network: "System", aiUsage: "Work",
};

/** Today's capsules under the IDs presets use, with Focus and Network, which built-in presets name. Only AI usage reaches the network. */
const CAPSULES = [
  ...WIDGETS.map(({ id, label }) => ({ id: id === "ai" ? "aiUsage" : id, label })),
  { id: "focus", label: "Focus" },
  { id: "network", label: "Network" },
].map((capsule) => ({ ...capsule, network: capsule.id === "aiUsage", category: CATEGORY[capsule.id] ?? "Essentials" }))
  .sort((a, b) => CATEGORIES.indexOf(a.category) - CATEGORIES.indexOf(b.category));

type CapsuleFilter = "all" | "enabled" | "overridden" | "used" | Category;

const CAPSULE_FILTERS: { value: CapsuleFilter; label: string }[] = [
  { value: "all", label: "All capsules" },
  { value: "enabled", label: "Enabled" },
  { value: "overridden", label: "Overridden only" },
  { value: "used", label: "In use" },
  ...CATEGORIES.map((category) => ({ value: category, label: category })),
];

const AI_DISPLAYS = [{ value: "byProvider", label: "By provider" }, { value: "lowest", label: "Lowest balance" }];
const AI_INTERVALS = [1, 2, 5, 10, 15, 30].map((minutes) => ({ value: String(minutes), label: `${minutes} min` }));

/** Where a capsule field's value comes from in this preset, with Reset to shared when the preset overrides it. */
function FieldSource({ overridden, shared, reset }: { overridden: boolean; shared: string; reset?: () => void }) {
  if (!overridden) return <p className="ws-muted wp-field-source">Using shared</p>;
  return <p className="wp-field-source">
    <b>Overridden</b> · Shared: {shared}
    {reset && <button type="button" className="btn sm link" onClick={reset}>Reset to shared</button>}
  </p>;
}

/** Each capsule's Display options, as in the design: Workspaces as numbers, names or dots, the clock with or without the day, readings standard or compact. */
function capsuleFormats(capsule: string): { value: string; label: string }[] {
  if (capsule === "workspaces") return [{ value: "numbers", label: "Numbers" }, { value: "names", label: "Names" }, { value: "dots", label: "Dots" }];
  if (capsule === "clock") return [{ value: "dayAndTime", label: "Day and time" }, { value: "timeOnly", label: "Time only" }];
  return [{ value: "standard", label: "Standard" }, { value: "compact", label: "Compact" }];
}

/** The Display option a capsule uses in a preset: the preset's own, else the shared one, else the first. */
function formatOf(capsule: string, shared: Record<string, Record<string, unknown>>, preset?: BarPresetSummary): string {
  const options = capsuleFormats(capsule);
  const value = preset?.overrides?.[capsule]?.format ?? shared[capsule]?.format;
  return typeof value === "string" && options.some((option) => option.value === value) ? value : options[0].value;
}

/** A capsule's own settings in the inspector: This preset or Shared defaults, its Display option and where the value comes from. */
function CapsuleFormat({ preset, capsule, name, shared, save }: {
  preset: BarPresetSummary;
  capsule: string;
  name: string;
  shared: Record<string, Record<string, unknown>>;
  save: (request: BarSettingsRequest) => void;
}) {
  const [scope, setScope] = useState<"preset" | "shared">(preset.builtIn ? "shared" : "preset");
  const options = capsuleFormats(capsule);
  const own = scope === "preset" ? preset.overrides?.[capsule] ?? {} : {};
  const value = formatOf(capsule, shared, scope === "preset" ? preset : undefined);
  const sharedValue = formatOf(capsule, shared);
  const locked = scope === "preset" && preset.builtIn;
  const set = (format: string) => void save(scope === "preset"
    ? { presetFile: { action: "setCapsule", id: preset.id, capsule, settings: { format } } }
    : { shared: { capsule, settings: { format } } });
  return (
    <div className="wp-bar-capsule-settings" role="group" aria-label={`${name} settings`}>
      <div className="wp-studio-tabs" role="group" aria-label="Change settings for">
        <button type="button" className="btn sm" aria-pressed={scope === "preset"} onClick={() => setScope("preset")}>This preset</button>
        <button type="button" className="btn sm" aria-pressed={scope === "shared"} onClick={() => setScope("shared")}>Shared defaults</button>
      </div>
      {scope === "preset" && Object.keys(own).length > 0 && !preset.builtIn && <button type="button" className="btn sm"
        aria-label={`Reset all ${name} settings in ${preset.name}`}
        onClick={() => void save({ presetFile: { action: "resetCapsule", id: preset.id, capsule } })}>Reset all</button>}
      <p className="ws-muted">{locked ? "Duplicate this preset to change its settings."
        : scope === "preset" ? "Changes here apply to this preset only." : "Changes apply to every preset that uses these defaults."}</p>
      <fieldset className="wp-studio-style" disabled={locked}>
        <Dropdown label={`${name} display`} className="fit" options={options} value={value} onChange={set} />
        {scope === "preset" && <FieldSource overridden={"format" in own} shared={options.find((option) => option.value === sharedValue)?.label ?? sharedValue}
          reset={preset.builtIn ? undefined : () => void save({ presetFile: { action: "resetCapsule", id: preset.id, capsule, field: "format" } })} />}
      </fieldset>
    </div>
  );
}

/**
 * AI usage display settings in the capsule's inspector: this preset's own, over the shared
 * defaults, or the shared defaults every preset uses. Accounts and sign-ins stay global.
 */
function AiUsageCapsule({ preset, shared, save }: {
  preset: BarPresetSummary;
  shared: Record<string, unknown>;
  save: (request: BarSettingsRequest) => void;
}) {
  const [scope, setScope] = useState<"preset" | "shared">(preset.builtIn ? "shared" : "preset");
  const { accounts } = aiUsageSettings(useSyncExternalStore(subscribeSettings, () => setting("aiUsage")));
  const own = scope === "preset" ? preset.overrides?.aiUsage ?? {} : {};
  // The values this scope shows: the shared ones, with the preset's own on top.
  const values = { ...shared, ...own };
  const interval = (from: Record<string, unknown>) => typeof from.intervalMinutes === "number" ? from.intervalMinutes : 5;
  const display = (from: Record<string, unknown>) => typeof from.display === "string" ? from.display : "byProvider";
  const shownIds = (from: Record<string, unknown>) => Array.isArray(from.accounts)
    ? from.accounts.filter((id): id is string => typeof id === "string") : accounts.map((account) => account.id);
  const locked = scope === "preset" && preset.builtIn;
  const set = (settings: Record<string, unknown>) => void save(scope === "preset"
    ? { presetFile: { action: "setCapsule", id: preset.id, capsule: "aiUsage", settings } }
    : { shared: { capsule: "aiUsage", settings } });
  const source = (field: string, shown: string) => scope === "preset" && <FieldSource overridden={field in own} shared={shown}
    reset={preset.builtIn ? undefined : () => void save({ presetFile: { action: "resetCapsule", id: preset.id, capsule: "aiUsage", field } })} />;
  const label = (options: { value: string; label: string }[], value: string) => options.find((option) => option.value === value)?.label ?? value;
  return (
    <div className="wp-bar-capsule-settings" role="group" aria-label="AI usage settings">
      <div className="wp-studio-tabs" role="group" aria-label="Change settings for">
        <button type="button" className="btn sm" aria-pressed={scope === "preset"} onClick={() => setScope("preset")}>This preset</button>
        <button type="button" className="btn sm" aria-pressed={scope === "shared"} onClick={() => setScope("shared")}>Shared defaults</button>
      </div>
      {scope === "preset" && Object.keys(own).length > 0 && !preset.builtIn && <button type="button" className="btn sm"
        aria-label={`Reset all AI usage settings in ${preset.name}`}
        onClick={() => void save({ presetFile: { action: "resetCapsule", id: preset.id, capsule: "aiUsage" } })}>Reset all</button>}
      <p className="ws-muted">{locked ? "Duplicate this preset to change its settings."
        : scope === "preset" ? "Changes here apply to this preset only." : "Changes apply to every preset that uses these defaults."}</p>
      <fieldset className="wp-studio-style" disabled={locked}>
        <Dropdown label="AI usage display" className="fit" options={AI_DISPLAYS} value={display(values)} onChange={(next) => set({ display: next })} />
        {source("display", label(AI_DISPLAYS, display(shared)))}
        <Dropdown label="AI usage check interval" className="fit" options={AI_INTERVALS}
          value={String(interval(values))} onChange={(minutes) => set({ intervalMinutes: Number(minutes) })} />
        {source("intervalMinutes", `${interval(shared)} min`)}
        {accounts.length > 1 && <fieldset className="wp-bar-accounts" aria-label="Accounts AI usage shows">
          {accounts.map((account) => <label key={account.id}>
            <input type="checkbox" checked={shownIds(values).includes(account.id)}
              onChange={(event) => set({ accounts: event.currentTarget.checked
                ? accounts.filter((other) => other.id === account.id || shownIds(values).includes(other.id)).map((other) => other.id)
                : shownIds(values).filter((id) => id !== account.id) })} />
            <span>{accountName(account)}</span>
          </label>)}
        </fieldset>}
        {accounts.length > 1 && source("accounts", Array.isArray(shared.accounts) ? `${shownIds(shared).length} accounts` : "All accounts")}
      </fieldset>
      <p className="ws-muted">AI usage is checked once, at the shortest interval among the bars showing it. Adding, removing and signing in to accounts applies to every preset.</p>
      <AiUsageChoices />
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

/** A capsule's icon and name, as chips and list rows show it. */
function CapsuleLabel({ id }: { id: string }) {
  return <><Icon name={CAPSULE_ICON[id] ?? "blank"} />{capsuleName(id)}</>;
}
const edgeName = (edge: BarEdge) => EDGES.find((option) => option.value === edge)?.label ?? edge;

const STYLE_SECTIONS = {
  look: PRESET_SECTIONS.filter((section) => section.title === "Glass" || section.title === "Type").flatMap((section) => section.fields),
  motion: PRESET_SECTIONS.find((section) => section.title === "Motion")?.fields ?? [],
};
const STYLE_DELAY = 300;

/** A preset's glass and type, or its motion, saved a moment after the last change. Built-in presets show theirs read-only. */
function PresetStyle({ preset, section, changeFile }: {
  preset: BarPresetSummary;
  section: keyof typeof STYLE_SECTIONS;
  changeFile: (request: NonNullable<BarSettingsRequest["presetFile"]>) => void;
}) {
  const [values, setValues] = useState<PresetValues>(() => presetValues(preset.style));
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const edit = <K extends keyof PresetValues>(key: K, value: PresetValues[K]) => {
    if (preset.builtIn) return;
    const next = { ...values, [key]: value };
    setValues(next);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => changeFile({ action: "setStyle", id: preset.id, style: storedPreset(next) }), STYLE_DELAY);
  };
  return <fieldset className="set-list wp-studio-style" disabled={preset.builtIn}>
    {STYLE_SECTIONS[section].map((field) => <Field key={field.key} field={field} values={values} locked={undefined} onChange={edit}
      idPrefix={`wp-bar-${preset.id}`} />)}
  </fieldset>;
}

const ALIGNS = [{ value: "start", label: "Start" }, { value: "centre", label: "Centre" }, { value: "end", label: "End" }];
const FINISHES = [{ value: "plain", label: "Plain" }, { value: "segments", label: "Segments" }, { value: "curved", label: "Curved corners" }];
const FALLBACKS = [{ value: "left", label: "Left" }, { value: "right", label: "Right" }];

/** A preset bar's size and style, behind a disclosure under its Edge and Length. */
function BarSettingsFields({ bar, index, change }: { bar: PresetBar; index: number; change: (update: Partial<PresetBar>) => void }) {
  const side = bar.edge === "left" || bar.edge === "right" || bar.edge === "outer";
  const thickness = bar.thickness ?? (side ? 44 : 36);
  const gap = bar.gap ?? 8;
  const slider = (label: string, key: "thickness" | "gap" | "margin" | "radius", value: number, min: number, max: number) =>
    <label className="wp-studio-slider">
      <span>{label}</span>
      <input type="range" aria-label={`${label} of bar ${index + 1}`} min={min} max={max} value={value}
        onChange={(event) => change({ [key]: Number(event.currentTarget.value) })} />
      <output>{value} px</output>
    </label>;
  return <details className="wp-studio-bar-settings">
    <summary>Bar settings · {thickness} px · {gap} px to windows</summary>
    {slider("Thickness", "thickness", thickness, 26, 60)}
    {slider("Gap to windows", "gap", gap, 0, 32)}
    {bar.length === "full"
      ? <Dropdown label={`Style of bar ${index + 1}`} className="fit" options={FINISHES} value={bar.finish ?? "plain"}
        onChange={(finish) => change({ finish: finish as PresetBar["finish"] })} />
      : <>
        {slider("Margin", "margin", Math.min(24, Math.max(1, bar.margin ?? 8)), 1, 24)}
        {slider("Corner radius", "radius", bar.radius ?? 12, 0, 30)}
      </>}
    {bar.edge === "outer" && <>
      <Dropdown label={`Fallback of bar ${index + 1}`} className="fit" options={FALLBACKS} value={bar.fallback ?? "left"}
        onChange={(fallback) => change({ fallback: fallback as PresetBar["fallback"] })} />
      <p className="ws-muted">Use the fallback on a middle display, which has no outer side.</p>
    </>}
    {bar.length === "fit" && <Dropdown label={`Align bar ${index + 1}`} className="fit" options={ALIGNS} value={bar.align ?? "centre"}
      onChange={(align) => change({ align: align as PresetBar["align"] })} />}
    <label className="ws-toggle">
      <span>System readings and AI usage on main display only</span>
      <Switch label={`Readings on main display only for bar ${index + 1}`} checked={bar.mainDisplayReadings ?? false}
        onChange={(mainDisplayReadings) => change({ mainDisplayReadings })} />
    </label>
  </details>;
}

/** Arranges a preset's bars: where each sits, its size, and which capsules go in which zone. */
function PresetBars({ preset, changeFile, selected, onSelect, onAddCapsule }: {
  preset: BarPresetSummary;
  changeFile: (request: NonNullable<BarSettingsRequest["presetFile"]>) => void;
  selected: string | null;
  onSelect: (capsule: string) => void;
  onAddCapsule: (bar: number) => void;
}) {
  const bars = preset.bars ?? [];
  const setBars = (next: PresetBar[]) => changeFile({ action: "setBars", id: preset.id, bars: next });
  const moveTo = (capsule: string, target: string) => setBars(movedTo(bars, capsule, target));
  const freeEdge = (["top", "bottom", "left", "right"] as const).find((edge) => !bars.some((bar) => clashes(edge, bar.edge)));
  const change = (index: number, update: Partial<PresetBar>) => setBars(bars.map((bar, at) => at === index ? { ...bar, ...update } : bar));
  return (
    <fieldset className="wp-studio-bars" disabled={preset.builtIn}>
      <div className="wp-bar-try">
        <p className="ws-muted wp-studio-hint">Drag a capsule to a position or use <b>Move to…</b></p>
        <button type="button" className="btn sm" disabled={!freeEdge}
          onClick={() => freeEdge && setBars([...bars, { edge: freeEdge, length: "floating" }])}><Icon name="plus" />Bar</button>
      </div>
      <div className="wp-bar-editor" role="group" aria-label={`Bars in ${preset.name}`}>
        {bars.map((bar, index) => <section key={`${bar.edge}-${index}`} className="wp-bar-editor-bar" data-edge={bar.edge} aria-label={`${edgeName(bar.edge)} bar`}>
          <div className="wp-bar-editor-head">
            <Dropdown label={`Edge of bar ${index + 1}`} className="fit" value={bar.edge}
              options={EDGES.filter((option) => option.value === bar.edge || !bars.some((other, at) => at !== index && clashes(option.value, other.edge)))}
              onChange={(edge) => change(index, { edge: edge as BarEdge })} />
            <Dropdown label={`Length of bar ${index + 1}`} className="fit" value={bar.length} options={LENGTHS}
              onChange={(length) => change(index, { length: length as BarLength })} />
            {bars.length > 1 && <button type="button" className="btn sm" onClick={() => setBars(bars.filter((_, at) => at !== index))}>Remove bar</button>}
            <button type="button" className="btn sm wp-studio-add" aria-label={`Add a capsule to the ${edgeName(bar.edge)} bar`}
              onClick={() => onAddCapsule(index)}><Icon name="plus" />Capsule</button>
          </div>
          <BarSettingsFields bar={bar} index={index} change={(update) => change(index, update)} />
          <div className="wp-bar-zones">
            {ZONES.map((zone) => <ul key={zone} className="wp-bar-zone" aria-label={`${edgeName(bar.edge)} bar · ${zoneName(bar.edge, zone)}`}
              onDragOver={(event) => { if (event.dataTransfer.types.includes(CAPSULE_DRAG)) event.preventDefault(); }}
              onDrop={(event) => { const capsule = event.dataTransfer.getData(CAPSULE_DRAG); if (capsule) { event.preventDefault(); moveTo(capsule, `${index}:${zone}`); } }}>
              <li className="ws-muted">{zoneName(bar.edge, zone)}</li>
              {(bar[zone] ?? []).map((capsule) => <li key={capsule} draggable={!preset.builtIn} data-selected={selected === capsule || undefined}
                onDragStart={(event) => { event.dataTransfer.setData(CAPSULE_DRAG, capsule); event.dataTransfer.effectAllowed = "move"; }}>
                <button type="button" className="wp-studio-chip" aria-pressed={selected === capsule} onClick={() => onSelect(capsule)}><CapsuleLabel id={capsule} /></button>
              </li>)}
              {(bar[zone] ?? []).length === 0 && <li className="ws-muted wp-studio-drop">Drop here</li>}
            </ul>)}
          </div>
        </section>)}
      </div>
    </fieldset>
  );
}

/** `bars` with `capsule` moved to `target` (`"<bar>:<zone>"`), or taken out of the preset when `target` is empty. */
function movedTo(bars: PresetBar[], capsule: string, target: string): PresetBar[] {
  const next = bars.map((bar) => ({ ...bar, start: (bar.start ?? []).filter((other) => other !== capsule),
    centre: (bar.centre ?? []).filter((other) => other !== capsule), end: (bar.end ?? []).filter((other) => other !== capsule) }));
  if (target) {
    const [index, zone] = target.split(":") as [string, Zone];
    const bar = next[Number(index)];
    if (bar) bar[zone] = [...(bar[zone] ?? []), capsule];
  }
  return next;
}

/** `bars` with `capsule` moved one place earlier (`-1`) or later (`1`) within its zone. */
function reordered(bars: PresetBar[], capsule: string, by: -1 | 1): PresetBar[] {
  return bars.map((bar) => {
    const next = { ...bar };
    for (const zone of ZONES) {
      const list = [...(bar[zone] ?? [])];
      const at = list.indexOf(capsule);
      if (at < 0 || at + by < 0 || at + by >= list.length) continue;
      [list[at], list[at + by]] = [list[at + by], list[at]];
      next[zone] = list;
    }
    return next;
  });
}

/** A preset's override of one capsule, in a few words: "Lowest balance · 2 min". */
function overrideText(values: Record<string, unknown>) {
  return Object.entries(values).map(([field, value]) => {
    if (field === "display") return AI_DISPLAYS.find((option) => option.value === value)?.label ?? String(value);
    if (field === "intervalMinutes") return `${String(value)} min`;
    if (field === "format") return [...capsuleFormats("workspaces"), ...capsuleFormats("clock"), ...capsuleFormats("cpu")]
      .find((option) => option.value === value)?.label ?? String(value);
    if (Array.isArray(value)) return `${value.length} ${value.length === 1 ? "account" : "accounts"}`;
    return String(value);
  }).join(" · ");
}

/** The selected capsule: On, where it sits, Move to and reorder, the presets that use it, and its settings. */
function CapsuleInspector({ preset, presets, capsule, changeFile, shared, save }: {
  preset: BarPresetSummary;
  presets: BarPresetSummary[];
  capsule: string | null;
  changeFile: (request: NonNullable<BarSettingsRequest["presetFile"]>) => void;
  shared: Record<string, Record<string, unknown>>;
  save: (request: BarSettingsRequest) => void;
}) {
  if (!capsule) {
    return <aside className="wp-studio-inspector" aria-label="Capsule settings">
      <p className="ws-muted">Select a capsule to change where it sits and how it shows.</p>
    </aside>;
  }
  const name = capsuleName(capsule);
  const bars = preset.bars ?? [];
  const at = bars.flatMap((bar, index) => ZONES.filter((zone) => bar[zone]?.includes(capsule)).map((zone) => `${index}:${zone}`))[0] ?? "";
  const zoneList = at ? bars[Number(at.split(":")[0])]?.[at.split(":")[1] as Zone] ?? [] : [];
  const position = zoneList.indexOf(capsule);
  const places = bars.flatMap((bar, index) => ZONES.map((zone) => ({ value: `${index}:${zone}`, label: `${edgeName(bar.edge)} bar · ${zoneName(bar.edge, zone)}` })));
  const setBars = (next: PresetBar[]) => changeFile({ action: "setBars", id: preset.id, bars: next });
  const users = presets.filter((entry) => entry.id === preset.id ? Boolean(at) : entry.capsules?.includes(capsule));
  return <aside className="wp-studio-inspector" aria-label="Capsule settings">
    <div className="wp-inspector-head">
      <h3><Icon name={CAPSULE_ICON[capsule] ?? "blank"} />{name}</h3>
      <Switch label={`Show ${name} in ${preset.name}`} checked={Boolean(at)} disabled={preset.builtIn || bars.length === 0}
        onChange={(on) => setBars(movedTo(bars, capsule, on ? "0:end" : ""))} />
    </div>
    {preset.builtIn
      ? <p className="ws-muted">Duplicate this preset to change its settings.</p>
      : <div className="wp-inspector-move">
        <Dropdown label={`Move ${name} to`} className="fit" value={at}
          options={[...(at ? [] : [{ value: "", label: "Not in this preset" }]), ...places, ...(at ? [{ value: "", label: "Remove from preset" }] : [])]}
          onChange={(target) => setBars(movedTo(bars, capsule, target))} />
        <button type="button" className="btn sm" aria-label={`Move ${name} up`} disabled={position <= 0}
          onClick={() => setBars(reordered(bars, capsule, -1))}><Icon name="up" /></button>
        <button type="button" className="btn sm" aria-label={`Move ${name} down`} disabled={position < 0 || position >= zoneList.length - 1}
          onClick={() => setBars(reordered(bars, capsule, 1))}><Icon name="down" /></button>
      </div>}
    {capsule === "aiUsage"
      ? <AiUsageCapsule key={preset.id} preset={preset} shared={shared.aiUsage ?? {}} save={save} />
      : <CapsuleFormat key={`${preset.id}-${capsule}`} preset={preset} capsule={capsule} name={name} shared={shared} save={save} />}
    <section className="wp-inspector-uses" aria-label={`Presets using ${name}`}>
      <h4>In {users.length} {users.length === 1 ? "preset" : "presets"}</h4>
      <ul>
        {users.map((entry) => {
          const own = entry.overrides?.[capsule];
          return <li key={entry.id}><span>{entry.name}</span>
            <span className="ws-muted">{own && Object.keys(own).length > 0 ? `Overrides · ${overrideText(own)}` : "Shared"}</span></li>;
        })}
      </ul>
      <p className="ws-muted wp-footnote">A shared change reaches every preset marked Shared.</p>
    </section>
  </aside>;
}

const STUDIO_TABS = [
  { value: "bars", label: "Bars and capsules" },
  { value: "look", label: "Glass and type" },
  { value: "motion", label: "Motion" },
] as const;

/** One preset as its own page: the capsule list, its bars and the selected capsule's settings, or its glass, type and motion. */
function PresetStudio({ preset, presets, status, display, save, onDone, onDuplicate, onUse, sample }: {
  preset: BarPresetSummary;
  /** This computer's Workspace numbers and front app for the preview. */
  sample?: BarSample;
  presets: BarPresetSummary[];
  status: NonNullable<BarSettings["status"]>;
  /** The display the editor was opened for, which Use preset asks about. */
  display?: BarDisplayStatus;
  save: (request: BarSettingsRequest) => void;
  onDone: () => void;
  onDuplicate: () => void;
  onUse: (display: BarDisplayStatus, scope: Scope) => void;
}) {
  const [asking, setAsking] = useState(false);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [previewOn, setPreviewOn] = useState(display?.id);
  const previewDisplay = status.displays.find((entry) => entry.id === previewOn) ?? display;
  const [tab, setTab] = useState<(typeof STUDIO_TABS)[number]["value"]>("bars");
  // The inspector opens on the preset's first capsule, as in the design, rather than an empty prompt.
  const [selected, setSelected] = useState<string | null>(() => preset.bars?.flatMap((bar) => [...(bar.start ?? []), ...(bar.centre ?? []), ...(bar.end ?? [])])[0] ?? null);
  const [catalogue, setCatalogue] = useState<number | null>(null);
  const changeFile = (presetFile: NonNullable<BarSettingsRequest["presetFile"]>) => save({ presetFile });
  return (
    <section className="wp-studio" aria-label={`Preset ${preset.name}`}>
      <header className="wp-studio-head">
        <button type="button" className="btn sm" aria-label="Back to displays" onClick={onDone}><Icon name="back" /></button>
        {renaming !== null
          ? <form className="wp-studio-rename" onSubmit={(event) => {
            event.preventDefault();
            if (renaming.trim()) changeFile({ action: "rename", id: preset.id, name: renaming.trim() });
            setRenaming(null);
          }}>
            <input aria-label={`New name for ${preset.name}`} value={renaming} autoFocus onChange={(event) => setRenaming(event.currentTarget.value)}
              onKeyDown={(event) => { if (event.key === "Escape") setRenaming(null); }} />
            <button type="submit" className="btn sm" disabled={!renaming.trim()}>Save</button>
          </form>
          : <h1>{preset.name}</h1>}
        {!preset.builtIn && renaming === null && <button type="button" className="btn sm" aria-label={`Rename ${preset.name}`}
          onClick={() => setRenaming(preset.name)}><Icon name="edit" /></button>}
        {preset.builtIn && <span className="badge">Read-only</span>}
        <div className="wp-studio-tabs" role="group" aria-label="Preset sections">
          {STUDIO_TABS.map((option) => <button key={option.value} type="button" className="btn sm" aria-pressed={tab === option.value}
            onClick={() => setTab(option.value)}>{option.label}</button>)}
        </div>
        <button type="button" className="btn sm" onClick={onDuplicate}>
          {preset.builtIn ? "Duplicate to edit" : "Duplicate"}</button>
        {display && <button type="button" className="btn sm ink" onClick={() => setAsking(true)}>Use preset</button>}
        <button type="button" className="btn sm" onClick={onDone}>Done</button>
      </header>
      {asking && display && <ScopeDialog name={preset.name} display={display} onCancel={() => setAsking(false)}
        onEvery={() => { onUse(display, "every"); setAsking(false); }} onOnly={() => { onUse(display, "only"); setAsking(false); }} />}
      {preset.builtIn && <p className="ws-muted">Built-in presets are read-only. Duplicate this preset to change its settings.</p>}
      {tab === "bars" && <div className="wp-studio-columns">
        <div className="wp-studio-left">
          <div className="wp-studio-left-head"><h3>Capsules</h3>
            <button type="button" className="btn sm link" onClick={() => setCatalogue(0)}>Catalogue</button></div>
          <CapsuleCatalogue presets={presets} preset={preset} changeFile={changeFile} selected={selected} onSelect={setSelected} />
        </div>
        <div className="wp-studio-middle">
          <PresetPreview preset={preset} displays={status.displays} display={previewDisplay} onDisplay={setPreviewOn}
            selected={selected} onSelect={setSelected} nameOf={capsuleName}
            sample={{ numbers: [1, 2, 3, 4, 5, 6], current: 1, app: "Editor", ...sample,
              formats: Object.fromEntries((preset.capsules ?? []).map((capsule) => [capsule, formatOf(capsule, status.shared ?? {}, preset)])) }} />
          <PresetBars preset={preset} changeFile={changeFile} selected={selected} onSelect={setSelected} onAddCapsule={setCatalogue} />
        </div>
        <CapsuleInspector preset={preset} presets={presets} capsule={selected} changeFile={changeFile} shared={status.shared ?? {}} save={save} />
      </div>}
      {catalogue !== null && <CatalogueDialog presets={presets} preset={preset} changeFile={changeFile} selected={selected}
        onSelect={setSelected} bar={catalogue} onClose={() => setCatalogue(null)} />}
      {tab === "look" && <PresetStyle key={`${preset.id}-look`} preset={preset} section="look" changeFile={changeFile} />}
      {tab === "motion" && <>
        <PresetStyle key={`${preset.id}-motion`} preset={preset} section="motion" changeFile={changeFile} />
        <LayoutChanges value={status.layoutNotice ?? DEFAULT_LAYOUT_NOTICE} onChange={(layoutNotice) => save({ layoutNotice })} />
      </>}
    </section>
  );
}

/** The capsules in the editor's left column and the catalogue: search, a filter, category groups, In N presets and network marks.
    Choosing a name opens its settings; the switch adds it to `addTo` or takes it out of the preset. */
function CapsuleCatalogue({ presets, preset, changeFile, selected, onSelect, addTo = 0, autoFocus = false }: {
  presets: BarPresetSummary[];
  preset: BarPresetSummary;
  changeFile: (request: NonNullable<BarSettingsRequest["presetFile"]>) => void;
  selected: string | null;
  onSelect: (capsule: string) => void;
  addTo?: number;
  autoFocus?: boolean;
}) {
  const [text, setText] = useState("");
  const [filter, setFilter] = useState<CapsuleFilter>("all");
  const query = text.trim().toLowerCase();
  const bars = preset.bars ?? [];
  const here = bars.flatMap((bar) => [...(bar.start ?? []), ...(bar.centre ?? []), ...(bar.end ?? [])]);
  const uses = (id: string) => presets.filter((entry) => entry.capsules?.includes(id) || (entry.id === preset.id && here.includes(id))).length;
  const overrides = (id: string) => presets.filter((entry) => entry.overridden?.includes(id));
  const matches = (capsule: (typeof CAPSULES)[number]) => ({
    all: true,
    enabled: here.includes(capsule.id),
    overridden: overrides(capsule.id).length > 0,
    used: uses(capsule.id) > 0,
  } as Record<string, boolean>)[filter] ?? capsule.category === filter;
  const shown = CAPSULES.filter((capsule) => capsule.label.toLowerCase().includes(query) && matches(capsule));
  const toggle = (capsule: string, on: boolean) => changeFile({ action: "setBars", id: preset.id,
    bars: movedTo(bars, capsule, on && bars[addTo] ? `${addTo}:end` : "") });
  return (
    <section className="wp-studio-capsules" aria-label="Capsule list">
      <label className="search wp-bar-capsule-search">
        <Icon name="search" />
        <input type="search" aria-label="Search capsules" placeholder="Search capsules" value={text} autoFocus={autoFocus}
          onChange={(event) => setText(event.currentTarget.value)} />
      </label>
      <Dropdown label="Show capsules" className="fit" options={CAPSULE_FILTERS} value={filter} onChange={(next) => setFilter(next as CapsuleFilter)} />
      <ul className="wp-bar-displays wp-capsule-list" aria-label="Capsules">
        {shown.map((capsule, index) => {
          const count = uses(capsule.id);
          const eyebrow = index === 0 || shown[index - 1].category !== capsule.category;
          return [
            eyebrow && <li key={`${capsule.category}-eyebrow`} role="presentation" className="wp-capsule-eyebrow">{capsule.category}</li>,
            <li key={capsule.id} data-selected={selected === capsule.id || undefined}>
              <span><button type="button" className="wp-studio-chip" aria-pressed={selected === capsule.id} onClick={() => onSelect(capsule.id)}><CapsuleLabel id={capsule.id} /></button>
                {capsule.network && <span className="wp-capsule-network">Uses the network</span>}
                {preset.overridden?.includes(capsule.id) && <span className="wp-override-dot" title="Overridden in this preset" />}</span>
              <span className="ws-muted">In {count} {count === 1 ? "preset" : "presets"}
                {overrides(capsule.id).length > 0 && <> · Overridden in {overrides(capsule.id).map((entry) => entry.name).join(", ")}</>}
                {overrides(capsule.id).filter((entry) => !entry.builtIn).map((entry) =>
                  <button key={entry.id} type="button" className="btn sm" aria-label={`Reset ${capsule.label} in ${entry.name} to shared`}
                    onClick={() => changeFile({ action: "resetCapsule", id: entry.id, capsule: capsule.id })}>Reset to shared</button>)}</span>
              <Switch label={`Show ${capsule.label} in ${preset.name}`} checked={here.includes(capsule.id)} disabled={preset.builtIn || bars.length === 0}
                onChange={(on) => toggle(capsule.id, on)} />
            </li>,
          ];
        })}
      </ul>
      {shown.length === 0 && <p className="ws-muted">{query ? <>No capsule matches “{text.trim()}”.</> : "No capsule matches this filter."}</p>}
    </section>
  );
}

/** The capsule catalogue as a dialog: every capsule, switched on into the chosen bar. Escape or Done closes it. */
function CatalogueDialog({ presets, preset, changeFile, selected, onSelect, bar, onClose }: {
  presets: BarPresetSummary[];
  preset: BarPresetSummary;
  changeFile: (request: NonNullable<BarSettingsRequest["presetFile"]>) => void;
  selected: string | null;
  onSelect: (capsule: string) => void;
  bar: number;
  onClose: () => void;
}) {
  const [addTo, setAddTo] = useState(bar);
  const bars = preset.bars ?? [];
  return (
    <div className="wp-studio-scrim" onKeyDown={(event) => { if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); onClose(); } }}>
      <div className="wp-studio-dialog" role="dialog" aria-modal="true" aria-label="Capsules">
        <h2>Capsules</h2>
        <p className="ws-muted">Select a name to configure it. Switch on a capsule to add it.</p>
        {bars.length > 1 && <Dropdown label="Add to" className="fit" value={String(addTo)} onChange={(next) => setAddTo(Number(next))}
          options={bars.map((entry, index) => ({ value: String(index), label: `${edgeName(entry.edge)} bar` }))} />}
        <CapsuleCatalogue presets={presets} preset={preset} changeFile={changeFile} selected={selected} onSelect={onSelect} addTo={addTo} autoFocus />
        <button type="button" className="btn sm ink" onClick={onClose}>Done</button>
      </div>
    </div>
  );
}

/** Names a new preset, which starts as a copy of Floating bar. */
function NewPresetDialog({ onCreate, onClose }: { onCreate: (name: string) => void; onClose: () => void }) {
  const [name, setName] = useState("");
  return (
    <div className="wp-studio-scrim" onKeyDown={(event) => { if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); onClose(); } }}>
      <form className="wp-studio-dialog" role="dialog" aria-modal="true" aria-label="New preset"
        onSubmit={(event) => { event.preventDefault(); if (name.trim()) onCreate(name.trim()); }}>
        <h2>New preset</h2>
        <p className="ws-muted">It starts as a copy of Floating bar.</p>
        <input aria-label="Preset name" value={name} autoFocus onChange={(event) => setName(event.currentTarget.value)} />
        <div className="wp-detail-actions">
          <button type="button" className="btn sm" onClick={onClose}>Cancel</button>
          <button type="submit" className="btn sm ink" disabled={!name.trim()}>Create</button>
        </div>
      </form>
    </div>
  );
}

export default function BarPage({ bar, saveStatus, workspaces, app }: {
  app?: string;
  bar: BarSettings;
  saveStatus: ReactNode;
  notched: boolean;
  readings: string[];
  workspaces: BarNumbers;
}) {
  const menuBar = hasMenuBar(useHost());
  const { status, save } = bar;
  const sample: BarSample = { numbers: workspaces.numbers.length ? workspaces.numbers : [1, 2, 3, 4, 5, 6], current: workspaces.current, app };
  const on = status?.enabled ?? false;
  const [editing, setEditing] = useState<string | null>(null);
  const [editingFor, setEditingFor] = useState<string | undefined>(undefined);
  const [naming, setNaming] = useState(false);
  const open = on ? status?.barPresets?.find((preset) => preset.id === editing) : undefined;
  const openPreset = (id: string, display?: string) => { setEditing(id); if (display !== undefined) setEditingFor(display); };
  // Duplicate to edit and New preset open the copy in the editor.
  // One copy per click: a second click while the first copy is being written does nothing.
  const duplicating = useRef(false);
  const duplicate = (id: string, name?: string, display?: string) => {
    if (duplicating.current) return;
    duplicating.current = true;
    void save({ presetFile: { action: "duplicate", id, ...(name ? { name } : {}) } })
      .then((next) => { if (next?.created) openPreset(next.created, display); })
      .finally(() => { duplicating.current = false; });
  };
  const applyPreset = (display: BarDisplayStatus, preset: string, scope: Scope) => {
    if (scope === "only") { void save({ display: { id: display.id, preset } }); return; }
    const kind = display.kind ?? (display.notched ? "notched" : "external");
    if (status?.rules) void save({ rules: { ...status.rules, [kind]: preset } });
    // Every clears this display's own choice, including a bar layout saved before presets.
    const legacy = Boolean(display.layout) && display.layout !== "auto";
    if (display.preset || legacy) void save({ display: { id: display.id, preset: "" } });
  };
  if (open && status) {
    const displays = status.displays;
    const display = displays.find((entry) => entry.id === editingFor) ?? displays.find((entry) => entry.main) ?? displays[0];
    return (
      <div className="wp-page">
        <PresetStudio key={open.id} sample={sample} preset={open} presets={status.barPresets ?? []} status={status} display={display}
          save={(request) => void save(request)} onDone={() => setEditing(null)}
          onDuplicate={() => duplicate(open.id, undefined, display?.id)} onUse={(target, scope) => applyPreset(target, open.id, scope)} />
      </div>
    );
  }
  return (
    <div className="wp-page">
      <PageHead title="Workspace bar" saveStatus={saveStatus}
        sub={!status ? "Loading…" : on ? "Select a display to choose its preset. Tiled windows leave room for the bar." : "Off. Windows use the full height of each display."}
        tools={<>
          {on && status?.barPresets && <button type="button" className="btn sm"
            onClick={() => setNaming(true)}><Icon name="plus" />New preset</button>}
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
      {naming && <NewPresetDialog onClose={() => setNaming(false)}
        onCreate={(name) => { duplicate("floating-bar", name); setNaming(false); }} />}
      {on && status?.barPresets && <PresetsPage status={status} presets={status.barPresets} sample={sample} save={(request) => void save(request)}
        onOpen={openPreset} onDuplicate={(id, display) => duplicate(id, undefined, display)} onUse={applyPreset} />}
    </div>
  );
}
