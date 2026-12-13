import { useState } from "react";
import Dropdown from "../app/Dropdown";
import { Icon } from "../app/icons";
import type { BarDisplayStatus, BarPresetRules, BarPresetSummary, PresetBar } from "../bar/api";
import { Card } from "./PageParts";

type Kind = keyof BarPresetRules;

const RULES: { kind: Kind; label: string; icon: "display" | "app" }[] = [
  { kind: "notched", label: "Notched built-in", icon: "app" },
  { kind: "builtin", label: "Built-in without notch", icon: "app" },
  { kind: "external", label: "External", icon: "display" },
  { kind: "ultrawide", label: "Ultrawide (≥ 21:9)", icon: "display" },
];

/** The short rule names under each screen in the overview. */
const CAPTION: Record<Kind, string> = {
  notched: "Notched built-in rule",
  builtin: "Built-in rule",
  external: "External rule",
  ultrawide: "Ultrawide rule",
};

/** The presets offered as Try a preset tiles, as in the design. */
const TRY = ["left-rail", "right-rail", "islands", "floating-bar", "outer-rail"];

/** What the design calls each kind of display in "Every … display". */
const EVERY: Record<Kind, string> = {
  notched: "Every notched built-in display",
  builtin: "Every built-in display without a notch",
  external: "Every external display",
  ultrawide: "Every ultrawide display",
};

function kindOf(display: BarDisplayStatus): Kind {
  if (display.kind) return display.kind as Kind;
  if (display.notched) return "notched";
  const area = display.area;
  return area && area.height > 0 && area.width * 9 >= area.height * 21 ? "ultrawide" : "external";
}

/** The line under a display's name: its notch, or its shape. */
function spec(display: BarDisplayStatus): string | null {
  if (display.notched) return "Camera notch";
  const area = display.area;
  if (!area || area.height <= 0) return null;
  const ratio = area.width / area.height;
  if (ratio >= 21 / 9 - 0.05) return "21:9";
  if (Math.abs(ratio - 16 / 10) < 0.02) return "16:10";
  if (Math.abs(ratio - 16 / 9) < 0.02) return "16:9";
  return `${area.width} × ${area.height}`;
}

function sideOf(bar: PresetBar, index: number, display: BarDisplayStatus): string {
  if (bar.edge !== "outer") return bar.edge;
  return display.sides?.[index] ?? "left";
}

/** One bar drawn on a screen in the overview: rails down a side, top and
    bottom bars across, Islands as three pills, Fit as one short pill. */
function ScreenBars({ bars, display }: { bars: PresetBar[]; display: BarDisplayStatus }) {
  return <>{bars.map((bar, index) => {
    const side = sideOf(bar, index, display);
    if (bar.length === "islands") {
      return <span key={index} className="wp-scr-islands" data-side={side} aria-hidden="true"><i /><i /><i /></span>;
    }
    return <i key={index} className={`wp-scr-bar ${bar.length}`} data-side={side} aria-hidden="true" />;
  })}</>;
}

/** Why a display shows the preset it does, for the caption under it. */
function reason(display: BarDisplayStatus, preset: BarPresetSummary | undefined, trial: boolean): string {
  if (trial) return "Preview only";
  if (display.preset) return "Only this display";
  const outer = preset?.bars?.findIndex((bar) => bar.edge === "outer") ?? -1;
  if (outer >= 0) return `Outer side · ${display.sides?.[outer] ?? "left"} here`;
  return CAPTION[kindOf(display)];
}

export function DisplaysOverview({ displays, presets, kept, selected, onSelect, shownPreset, trial }: {
  displays: BarDisplayStatus[];
  presets: BarPresetSummary[];
  kept: string[];
  selected: string | null;
  onSelect: (id: string) => void;
  shownPreset: (display: BarDisplayStatus) => string | undefined;
  trial: string | null;
}) {
  const placed = displays.filter((display) => display.area);
  const left = Math.min(...placed.map((display) => display.area!.x));
  const top = Math.min(...placed.map((display) => display.area!.y));
  const width = Math.max(...placed.map((display) => display.area!.x + display.area!.width)) - left;
  const height = Math.max(...placed.map((display) => display.area!.y + display.area!.height)) - top;
  const percent = (value: number, of: number) => `${(value / of) * 100}%`;
  const head = trial ? `Preview only · ${presets.find((preset) => preset.id === trial)?.name ?? trial}`
    : kept.length > 0 ? `${kept.join(", ")} · Closed` : displays.length === 1 ? displays[0].name : `${displays.length} displays`;
  return (
    <section className="wp-displays" aria-label="Displays">
      <header className="wp-displays-head">
        <h2>Displays</h2>
        <span className="ws-muted">{head}</span>
      </header>
      {placed.length > 0 && <div className="wp-displays-map" style={{ aspectRatio: `${width} / ${height}` }}>
        {placed.map((display) => {
          const area = display.area!;
          const id = shownPreset(display);
          const preset = presets.find((entry) => entry.id === id);
          const trying = Boolean(trial && display.id === selected) || Boolean(trial && selected === null);
          return <button key={display.id} type="button" className="wp-screen" aria-pressed={selected === display.id}
            aria-label={`${display.name}${display.main ? ", main" : ""}: ${preset?.name ?? "no preset"}`}
            style={{ left: percent(area.x - left, width), top: percent(area.y - top, height), width: percent(area.width, width), height: percent(area.height, height) }}
            onClick={() => onSelect(display.id)}>
            <span className="wp-screen-wall">
              <ScreenBars bars={preset?.bars ?? []} display={display} />
              <span className="wp-screen-caption">
                <b>{display.name}{display.main && " · Main"}</b>
                <span>{preset?.name ?? "No preset"}</span>
                <small>{reason(display, preset, trying)}</small>
              </span>
            </span>
          </button>;
        })}
      </div>}
    </section>
  );
}

export function DisplayDetails({ display, presets, rules, trial, every, onTry, onEvery, onCancel, onUse, onFollow, onChoose, onOpen, onDuplicate }: {
  display: BarDisplayStatus;
  presets: BarPresetSummary[];
  rules?: BarPresetRules;
  trial: string | null;
  every: boolean;
  onTry: (id: string) => void;
  onEvery: (every: boolean) => void;
  onCancel: () => void;
  onOpen: (id: string) => void;
  onDuplicate: (id: string) => void;
  onUse: (id: string, scope: "every" | "only") => void;
  onFollow: () => void;
  onChoose: (id: string) => void;
}) {
  const [asking, setAsking] = useState<string | null>(null);
  const kind = kindOf(display);
  const rulePreset = rules?.[kind];
  const name = (id: string | undefined) => presets.find((preset) => preset.id === id)?.name ?? id ?? "";
  const shown = trial ?? display.showing ?? display.preset ?? rulePreset;
  const preset = presets.find((entry) => entry.id === shown);
  const source = trial ? "Preview only"
    : display.preset ? `Only this display · Rule uses ${name(rulePreset)}`
      : `${RULES.find((rule) => rule.kind === kind)?.label} rule`;
  const tiles = TRY.map((id) => presets.find((entry) => entry.id === id)).filter((entry): entry is BarPresetSummary => Boolean(entry));
  return (
    <Card id="ws-bar-display" title={display.name} className="wp-display-details"
      tools={<span className="badge">{display.preset ? "Override" : "Follows rule"}</span>}>
      {spec(display) && <p className="ws-muted wp-detail-spec">{spec(display)}</p>}
      <p className="wp-detail-preset">
        <Icon name={preset?.builtIn ? "lock" : "edit"} />
        <b>{preset?.name ?? "No preset"}</b>
        {preset?.builtIn && <span className="ws-muted">{trial ? "Preview only" : "Read-only"}</span>}
      </p>
      <p className="ws-muted">{source}</p>
      {preset && <div className="wp-detail-actions">
        <button type="button" className="btn sm" onClick={() => onOpen(preset.id)}>{preset.builtIn ? "View preset" : "Edit preset"}</button>
        {preset.builtIn && <button type="button" className="btn sm" onClick={() => onDuplicate(preset.id)}>Duplicate to edit</button>}
      </div>}
      {display.fallback && <p className="notice warn" role="status"><Icon name="info" /><span>{display.fallback}</span></p>}
      <div className="wp-detail-actions">
        {display.preset && !trial && <button type="button" className="btn sm" onClick={onFollow}>Follow rule</button>}
        <Dropdown label={`Choose preset for ${display.name}`} className="fit"
          options={[{ value: "", label: "Choose preset…" }, ...presets.map((entry) => ({ value: entry.id, label: entry.name }))]}
          value={display.preset ?? ""} onChange={(id) => { if (id) setAsking(id); }} />
      </div>
      <div className="wp-try-head">
        <h4>Try a preset</h4>
        <button type="button" className="btn sm link" onClick={() => onEvery(!every)}>{every ? "Try on this display" : "Try on every display"}</button>
      </div>
      <div className="wp-try-tiles" role="group" aria-label="Try a preset">
        {tiles.map((tile) => <button key={tile.id} type="button" className="wp-try-tile" aria-pressed={trial === tile.id}
          onClick={() => onTry(tile.id)}>
          <span className="wp-try-mini" aria-hidden="true"><ScreenBars bars={tile.bars ?? []} display={display} /></span>
          {tile.name}
        </button>)}
      </div>
      {trial && <div className="wp-try-foot">
        <button type="button" className="btn sm" onClick={onCancel}>Cancel</button>
        <button type="button" className="btn sm primary" onClick={() => setAsking(trial)}>Use preset</button>
      </div>}
      {asking && <div className="wp-scope" role="dialog" aria-label={`Use ${name(asking)} on…`}>
        <h4>Use {name(asking)} on…</h4>
        <button type="button" className="btn" onClick={() => { onUse(asking, "every"); setAsking(null); }}>
          <b>{EVERY[kind]}</b><span className="ws-muted">Updates the rule and clears this display’s override.</span>
        </button>
        <button type="button" className="btn" onClick={() => { onChoose(asking); setAsking(null); }}>
          <b>Only this display</b><span className="ws-muted">Keeps the rule for the others.</span>
        </button>
        <button type="button" className="btn sm" onClick={() => setAsking(null)}>Cancel</button>
      </div>}
    </Card>
  );
}

export function DisplayRules({ rules, presets, change }: {
  rules: BarPresetRules;
  presets: BarPresetSummary[];
  change: (rules: BarPresetRules) => void;
}) {
  const options = presets.map((preset) => ({ value: preset.id, label: preset.name }));
  return (
    <Card id="ws-bar-rules" title="Display rules">
      <p className="ws-muted">Ultrawide takes priority over External. Individual overrides stay in place.</p>
      <ul className="wp-bar-displays" aria-label="Display rules">
        {RULES.map(({ kind, label, icon }) => <li key={kind}>
          <span><Icon name={icon} /> {label}</span>
          <Dropdown label={`Preset for ${label}`} className="fit" options={options} value={rules[kind]}
            onChange={(preset) => change({ ...rules, [kind]: preset })} />
        </li>)}
      </ul>
    </Card>
  );
}

export function UsedBefore({ kept, presets, choose }: {
  kept: { id: string; name: string; preset?: string }[];
  presets: BarPresetSummary[];
  choose: (id: string, preset: string) => void;
}) {
  if (kept.length === 0) return null;
  return (
    <section className="wp-used-before" aria-label="Used before">
      <h3>Used before</h3>
      <ul>
        {kept.map((display) => <li key={display.id}>
          <b>{display.name}</b>
          <Dropdown label={`Preset for ${display.name}`} className="fit" value={display.preset ?? ""}
            options={[{ value: "", label: "Follow rule" },
              ...presets.map((preset) => ({ value: preset.id, label: preset.name }))]}
            onChange={(preset) => choose(display.id, preset)} />
        </li>)}
      </ul>
    </section>
  );
}
