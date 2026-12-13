import { useEffect, useState, type CSSProperties } from "react";
import Dropdown from "../app/Dropdown";
import { Icon } from "../app/icons";
import { Switch } from "../app/controls";
import type { BarDisplayStatus, BarPresetRules, BarPresetSummary, PresetBar } from "../bar/api";
import { Card } from "./PageParts";
import { BarDrawing, type BarSample, type BarSelect } from "./BarDrawing";
import { roomFor } from "./barRoom";
import { useWidth } from "./useWidth";

/** The Workspace numbers and front app the drawings show when the page has none of its own. */
const SAMPLE: BarSample = { numbers: [1, 2, 3, 4, 5, 6], current: 1, app: "Editor" };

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
  if (display.notched) return display.notchWidth ? `Camera notch · ${Math.round(display.notchWidth)} px` : "Camera notch";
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
  return display.sides?.[index] ?? bar.fallback ?? "left";
}

/** One bar drawn on a screen in the overview: rails down a side, top and
    bottom bars across, Islands as three pills, Fit as one short pill. */
function ScreenBars({ bars, display, notch }: { bars: PresetBar[]; display: BarDisplayStatus; notch?: boolean }) {
  // The Notch preset draws as a black tab with the camera at the top, with its groups either side.
  if (notch) return <span className="wp-scr-notch" aria-hidden="true"><i /><b><em /></b><i /></span>;
  return <>{bars.map((bar, index) => {
    const side = sideOf(bar, index, display);
    if (bar.length === "islands") {
      return <span key={index} className="wp-scr-islands" data-side={side} aria-hidden="true"><i /><i /><i /></span>;
    }
    return <i key={index} className={`wp-scr-bar ${bar.length}`} data-side={side} aria-hidden="true" />;
  })}</>;
}

/**
 * The editor's live preview: the preset's bars drawn on one display at its shape, with tiled
 * windows in the room the bars leave, and a picker for which display to preview on.
 */
export function PresetPreview({ preset, displays, display, onDisplay, selected, onSelect, nameOf, sample = SAMPLE }: {
  sample?: BarSample;
  preset: BarPresetSummary;
  displays: BarDisplayStatus[];
  display: BarDisplayStatus | undefined;
  onDisplay: (id: string) => void;
  selected: string | null;
  onSelect: (capsule: string) => void;
  nameOf: (capsule: string) => string;
}) {
  const screenSize = useWidth<HTMLDivElement>();
  if (!display) return null;
  const bars = preset.bars ?? [];
  const closeups = (across: boolean) => bars.map((bar, index) => ({ bar, side: sideOf(bar, index, display), index }))
    .filter(({ side }) => (side === "top" || side === "bottom") === across)
    .map(({ bar, side, index }) => <BarCloseup key={index} bar={bar} side={side} notched={display.notched} notchWidth={display.notchWidth} sample={sample} span={area?.width}
      label={`${side[0].toUpperCase()}${side.slice(1)} · ${bar.thickness ?? (across ? 36 : 44)} px`}
      select={{ selected, onSelect, nameOf }} />);
  const area = display.area;
  const [screenRef, screenWidth] = screenSize;
  const width = area && area.height > 0 ? area.width : 1600;
  const height = area && area.height > 0 ? area.height : 1000;
  return (
    <section className="wp-preview" aria-label={`Preview of ${preset.name}`}>
      <header className="wp-preview-head">
        {displays.length > 1
          ? <Dropdown label="Preview on" className="fit" value={display.id} onChange={onDisplay}
            options={displays.map((entry) => ({ value: entry.id, label: entry.name }))} />
          : <b>{display.name}</b>}
        {spec(display) && <span className="ws-muted">{spec(display)}</span>}
        <span className="badge">Preview only</span>
      </header>
      <div className="wp-preview-body">
        <div ref={screenRef} className="wp-preview-screen" style={{ aspectRatio: `${width} / ${height}`, width: `min(100%, ${Math.round(280 * width / height)}px)`,
          ...(screenWidth > 0 && { height: screenWidth * height / width }) }}>
          <span className="wp-screen-wall" style={{ "--u": `${Math.max(screenWidth - 6, 0) / width}px` } as CSSProperties}>
            <ScreenTiles bars={bars} display={display} />
            {bars.map((bar, index) => <BarDrawing key={index} bar={bar} side={sideOf(bar, index, display)} notched={display.notched} notchWidth={display.notchWidth} sample={sample} />)}
          </span>
        </div>
        <div className="wp-closeups" aria-label="Side bars at actual size" role="group">{closeups(false)}</div>
      </div>
      {closeups(true).length > 0 && <div className="wp-closeups" data-side="across" aria-label="Top and bottom bars at actual size" role="group">{closeups(true)}</div>}
    </section>
  );
}


/** Tiled windows drawn to scale in the room a display's bars leave, each with its title dots. */
function ScreenTiles({ bars, display }: { bars: PresetBar[]; display: BarDisplayStatus }) {
  const room = roomFor(bars.map((bar, index) => ({ bar, side: sideOf(bar, index, display) })));
  const at = (pixels: number) => `calc(var(--u) * ${pixels})`;
  return <span className="wp-screen-tiles" aria-hidden="true"
    style={{ top: at(room.top), bottom: at(room.bottom), left: at(room.left), right: at(room.right), gap: at(8) }}>
    <i /><i />
  </span>;
}

/** Why a display shows the preset it does, for the caption under it. */
function reason(display: BarDisplayStatus, preset: BarPresetSummary | undefined, trial: boolean): string {
  if (trial) return "Preview only";
  if (display.preset) return "Only this display";
  const outer = preset?.bars?.findIndex((bar) => bar.edge === "outer") ?? -1;
  if (outer >= 0) return `Outer side · ${display.sides?.[outer] ?? "left"} here`;
  return CAPTION[kindOf(display)];
}

/** The width a top or bottom close-up needs for its capsules at actual size. Narrower strips scale the bar down to fit. */
const ACTUAL = 1180;

/** The height a side bar's close-up needs for its capsules at actual size. */
const RAIL = 440;

/** One display's bars at actual size on a strip of its wallpaper, with which display and edge above it.
    Where the strip is narrower than the bar needs, the bar is scaled down to fit, never cut off. */
function BarCloseup({ bar, side, label, notched, notchWidth, sample, select, span, length, hideLabel, onScale }: {
  bar: PresetBar; side: string; label: string; notched: boolean; notchWidth?: number; sample: BarSample; select?: BarSelect;
  /** The display's width in pixels: a close-up never draws wider than its display. */
  span?: number;
  /** How tall a side bar's strip draws, such as the height of the screen beside it. */
  length?: number;
  hideLabel?: boolean;
  onScale?: (scaled: boolean) => void;
}) {
  const vertical = side === "left" || side === "right";
  const thickness = bar.thickness ?? (vertical ? 44 : 36);
  const margin = bar.length === "full" ? 0 : bar.margin ?? 8;
  const room = thickness + margin * 2;
  const [stripRef, stripWidth] = useWidth<HTMLSpanElement>();
  const needs = vertical ? RAIL : Math.min(span ?? ACTUAL, ACTUAL);
  // A rail beside a shorter screen scales down to the screen's height; a top or bottom bar to the strip's width.
  const scale = vertical ? (length && length < RAIL ? length / RAIL : 1)
    : stripWidth > 0 && stripWidth < needs ? stripWidth / needs : 1;
  const scaled = scale < 1;
  useEffect(() => { onScale?.(scaled); }, [onScale, scaled]);
  const drawing = <BarDrawing bar={bar} side={side} notched={notched} notchWidth={notchWidth} sample={sample} select={select} />;
  return <figure className="wp-closeup" data-orient={vertical ? "vertical" : "horizontal"}>
    <figcaption className={hideLabel ? "visually-hidden" : undefined}>{label}{scaled && ` · ${Math.round(scale * 100)}%`}</figcaption>
    <span ref={stripRef} className="wp-closeup-strip"
      style={vertical ? { width: Math.round(room * scale), height: Math.round(RAIL * scale) } : { height: Math.round(room * scale) }}>
      {scaled
        ? <span className="wp-closeup-track" style={vertical ? { width: room, height: RAIL, transform: `scale(${scale})` }
          : { width: needs, height: room, transform: `scale(${scale})` }}>{drawing}</span>
        : drawing}
    </span>
  </figure>;
}

export function DisplaysOverview({ displays, presets, kept, selected, onSelect, shownPreset, trial, sample = SAMPLE }: {
  sample?: BarSample;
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
  const [tiles, setTiles] = useState(true);
  const [mapRef, mapWidth] = useWidth<HTMLDivElement>();
  const [scaledKeys, setScaledKeys] = useState<Record<string, boolean>>({});
  const scaled = Object.values(scaledKeys).some(Boolean);
  const closeups = placed.flatMap((display) => {
    const bars = presets.find((entry) => entry.id === shownPreset(display))?.bars ?? [];
    const many = placed.length > 1;
    return bars.map((bar, index) => {
      const side = sideOf(bar, index, display);
      const edge = `${side[0].toUpperCase()}${side.slice(1)}`;
      return { bar, side, notched: display.notched, notchWidth: display.notchWidth, span: display.area?.width, label: many ? `${display.name} · ${edge}` : edge, key: `${display.id}-${index}` };
    });
  });
  const mapHeight = mapWidth > 0 ? mapWidth * height / width : undefined;
  const single = placed.length === 1;
  const rails = (side: string) => closeups.filter((closeup) => closeup.side === side)
    .map((closeup) => <BarCloseup key={closeup.key} bar={closeup.bar} side={closeup.side} label={closeup.label} notched={closeup.notched} notchWidth={closeup.notchWidth} sample={sample} span={closeup.span}
      length={single ? mapHeight : undefined} hideLabel={single && (side === "left" || side === "right")}
      onScale={(value) => setScaledKeys((now) => now[closeup.key] === value ? now : { ...now, [closeup.key]: value })} />);
  const head = trial ? `Preview only · ${presets.find((preset) => preset.id === trial)?.name ?? trial}`
    : kept.length > 0 ? `${kept.join(", ")} · Closed` : displays.length === 1 ? spec(displays[0]) ?? displays[0].name : `${displays.length} displays`;
  return (
    <section className="wp-displays" aria-label="Displays">
      <header className="wp-displays-head">
        <h2>Displays</h2>
        <span className="ws-muted">{head}</span>
        <span className="ws-muted wp-displays-note">{scaled ? "Bar close-ups scaled to fit" : "Bar close-ups at actual size"}</span>
        <label className="ws-toggle wp-displays-tiles">
          <span>Tiled windows</span>
          <Switch label="Show tiled windows" checked={tiles} onChange={setTiles} />
        </label>
      </header>
      {placed.length > 0 && <div className="wp-arrange">
      <div className="wp-closeups" data-side="left" aria-label="Left bars at actual size" role="group">{rails("left")}</div>
      <div ref={mapRef} className="wp-displays-map" style={{ aspectRatio: `${width} / ${height}`, ...(mapWidth > 0 && { height: mapWidth * height / width }) }}>
        {placed.map((display) => {
          const area = display.area!;
          const id = shownPreset(display);
          const preset = presets.find((entry) => entry.id === id);
          const trying = Boolean(trial && display.id === selected) || Boolean(trial && selected === null);
          return <button key={display.id} type="button" className="wp-screen" aria-pressed={selected === display.id}
            aria-label={`${display.name}${display.main ? ", main" : ""}: ${preset?.name ?? "no preset"}`}
            style={{ left: percent(area.x - left, width), top: percent(area.y - top, height), width: percent(area.width, width), height: percent(area.height, height) }}
            onClick={() => onSelect(display.id)}>
            <span className="wp-screen-wall" style={{ "--u": `${Math.max(mapWidth * area.width / width - 19, 0) / area.width}px` } as CSSProperties}>
              {tiles && <ScreenTiles bars={preset?.bars ?? []} display={display} />}
              {(preset?.bars ?? []).map((bar, index) =>
                <BarDrawing key={index} bar={bar} side={sideOf(bar, index, display)} notched={display.notched} notchWidth={display.notchWidth} sample={sample} />)}
              <span className="wp-screen-caption">
                <b>{display.name}{display.main && " · Main"}</b>
                <span>{preset?.name ?? "No preset"}</span>
                <small>{reason(display, preset, trying)}</small>
              </span>
            </span>
          </button>;
        })}
      </div>
      <div className="wp-closeups" data-side="right" aria-label="Right bars at actual size" role="group">{rails("right")}</div>
      </div>}
      {closeups.some((closeup) => closeup.side === "top" || closeup.side === "bottom") &&
        <div className="wp-closeups" data-side="across" aria-label="Top and bottom bars at actual size" role="group">
          {[...rails("top"), ...rails("bottom")]}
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
  const [picking, setPicking] = useState(false);
  const kind = kindOf(display);
  const rulePreset = rules?.[kind];
  const name = (id: string | undefined) => presets.find((preset) => preset.id === id)?.name ?? id ?? "";
  const shown = trial ?? display.showing ?? display.preset ?? rulePreset;
  const preset = presets.find((entry) => entry.id === shown);
  // Before presets are saved, a display's old bar layout can choose its preset instead of its rule.
  // An old layout that gives the rule's preset changes nothing, so the display reads as following the rule.
  const legacy = !display.preset && Boolean(display.layout) && display.layout !== "auto"
    && !(display.showing && display.showing === rulePreset);
  const source = trial ? "Preview only"
    : display.preset ? `Only this display · Rule uses ${name(rulePreset)}`
      : legacy ? `Your bar layout from before presets · Rule uses ${name(rulePreset)}`
        : `${RULES.find((rule) => rule.kind === kind)?.label} rule`;
  // The display's sides belong to the preset it shows now, so other presets' Outer side bars use their own fallback.
  const unplaced = { ...display, sides: undefined };
  const tiles = (display.notched ? ["notch", ...TRY.slice(0, 4)] : TRY).map((id) => presets.find((entry) => entry.id === id)).filter((entry): entry is BarPresetSummary => Boolean(entry));
  return (
    <Card id="ws-bar-display" title={display.name} className="wp-display-details"
      tools={<span className="badge">{display.preset ? "Override" : legacy ? "Saved layout" : "Follows rule"}</span>}>
      {spec(display) && <p className="ws-muted wp-detail-spec">{spec(display)}</p>}
      <div className="wp-detail-head">
        <p className="wp-detail-preset"><b>{preset?.name ?? "No preset"}</b><span className="ws-muted">{source}</span></p>
        <div className="wp-detail-actions">
          {(display.preset || legacy) && !trial && <button type="button" className="btn sm" onClick={onFollow}>Follow rule</button>}
          <button type="button" className="btn sm" aria-label={`Choose preset for ${display.name}`} onClick={() => setPicking(true)}>Choose preset…</button>
        </div>
      </div>
      {display.fallback && <p className="notice warn" role="status"><Icon name="info" /><span>{display.fallback}</span></p>}
      <div className="wp-try-head">
        <h4>Try a preset</h4>
        <button type="button" className="btn sm link" onClick={() => onEvery(!every)}>{every ? "Try on this display" : "Try on every display"}</button>
      </div>
      <div className="wp-try-tiles" role="group" aria-label="Try a preset">
        {tiles.map((tile) => <button key={tile.id} type="button" className="wp-try-tile" aria-pressed={trial === tile.id}
          onClick={() => onTry(tile.id)}>
          <span className="wp-try-mini" aria-hidden="true"><ScreenBars bars={tile.bars ?? []} display={unplaced} notch={tile.id === "notch"} /></span>
          {tile.name}
        </button>)}
      </div>
      {trial && preset && <p className="notice info wp-try-note" role="status"><Icon name="info" />
        <span>Previewing <b>{preset.name}</b>{every ? " on every display" : ""}. Nothing changes until you choose Use preset.</span></p>}
      {preset && <div className="wp-detail-foot">
        <p className="wp-detail-readonly">
          <span><Icon name={preset.builtIn ? "lock" : "edit"} /><b>{preset.name}</b>
            {preset.builtIn && <span className="ws-muted">{trial ? "Preview only" : "Read-only"}</span>}</span>
          <span className="ws-muted">{about(preset)}</span>
        </p>
        <div className="wp-detail-actions">
          <button type="button" className="btn sm" onClick={() => onOpen(preset.id)}><Icon name="edit" />{preset.builtIn ? "View preset" : "Edit preset"}</button>
          {trial ? <>
            <button type="button" className="btn sm" onClick={onCancel}>Cancel</button>
            <button type="button" className="btn sm ink" onClick={() => setAsking(trial)}>Use preset</button>
          </> : preset.builtIn && <button type="button" className="btn sm ink" onClick={() => onDuplicate(preset.id)}><Icon name="copy" />Duplicate to edit</button>}
        </div>
      </div>}
      {picking && <PresetPicker presets={presets} display={display} current={display.showing ?? display.preset ?? rulePreset}
        onPick={(id) => { setPicking(false); setAsking(id); }} onClose={() => setPicking(false)} />}
      {asking && <ScopeDialog name={name(asking)} display={display} onEvery={() => { onUse(asking, "every"); setAsking(null); }}
        onOnly={() => { onChoose(asking); setAsking(null); }} onCancel={() => setAsking(null)} />}
    </Card>
  );
}

const LENGTH_TEXT: Record<PresetBar["length"], string> = { floating: "Floating bar", full: "Full-length bar", islands: "Islands", fit: "Fit-to-content pill" };
const EDGE_TEXT: Record<PresetBar["edge"], string> = { top: "at the top", bottom: "at the bottom", left: "on the left", right: "on the right", outer: "on the outer side" };

/** Each built-in preset's purpose, from the design's built-in table. */
const PURPOSE: Record<string, string> = {
  notch: "Keep Workspaces either side of the camera.",
  "floating-bar": "Inset a single bar across the top.",
  "outer-rail": "Keep the space between displays clear.",
  islands: "Spread three groups across a wide display.",
  "left-rail": "Stack Workspaces down the left edge.",
  "right-rail": "Stack Workspaces down the right edge.",
  strip: "Fit status and Workspaces in 28 px.",
  "bottom-bar": "Keep the top clear for the menu bar.",
  "centre-pill": "Keep Workspaces and time within sight on wide screens.",
  "floating-rail": "Inset the rail on the outer edge.",
  frame: "Curve the top panel into the corners.",
  "top-and-bottom": "Separate status above from Workspaces below.",
};

/** A built-in preset's purpose, or a custom preset's bars in words. */
function about(preset: BarPresetSummary) {
  return (preset.builtIn && PURPOSE[preset.id]) || describe(preset.bars ?? []);
}

/** A preset's bars in words: "Full-length bar on the outer side". */
function describe(bars: PresetBar[]) {
  return bars.map((bar) => `${LENGTH_TEXT[bar.length]} ${EDGE_TEXT[bar.edge]}`).join(" · ") || "No bars";
}

/** Choose a preset: every preset with its diagram on this display, its bars in words, and whether it can be edited. */
function PresetPicker({ presets, display, current, onPick, onClose }: {
  presets: BarPresetSummary[];
  display: BarDisplayStatus;
  current?: string;
  onPick: (id: string) => void;
  onClose: () => void;
}) {
  return <div className="wp-studio-scrim" onKeyDown={(event) => { if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); onClose(); } }}>
    <div className="wp-studio-dialog wp-picker" role="dialog" aria-modal="true" aria-label="Choose a preset">
      <h2>Choose a preset</h2>
      {[presets.filter((preset) => preset.builtIn), presets.filter((preset) => !preset.builtIn)].map((group, groupIndex) => group.length > 0 && <section key={groupIndex}
        className="wp-picker-group" aria-label={groupIndex === 0 ? "Built-in presets" : "Your presets"}>
        {groupIndex === 1 && <h3>Your presets</h3>}
        <div className="wp-picker-grid">
          {group.map((preset, index) => <button key={preset.id} type="button" className="wp-picker-card" aria-pressed={preset.id === current}
            aria-label={preset.name} autoFocus={groupIndex === 0 && index === 0} onClick={() => onPick(preset.id)}>
            <span className="wp-try-mini" aria-hidden="true"><ScreenBars bars={preset.bars ?? []} display={{ ...display, sides: undefined }} notch={preset.id === "notch"} /></span>
            <span className="wp-picker-text"><b>{preset.name}</b><span className="ws-muted">{about(preset)}</span></span>
            <Icon name={preset.builtIn ? "lock" : "edit"} />
          </button>)}
        </div>
      </section>)}
      <button type="button" className="btn sm" onClick={onClose}>Cancel</button>
    </div>
  </div>;
}

/** Asks where a preset applies: every display of this one's kind, which updates the rule, or only this display. */
export function ScopeDialog({ name, display, onEvery, onOnly, onCancel }: {
  name: string;
  display: BarDisplayStatus;
  onEvery: () => void;
  onOnly: () => void;
  onCancel: () => void;
}) {
  // Escape closes this question before it can end a tried preset.
  useEffect(() => {
    const close = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      onCancel();
    };
    window.addEventListener("keydown", close, true);
    return () => window.removeEventListener("keydown", close, true);
  }, [onCancel]);
  return <div className="wp-scope-ask" role="dialog" aria-label={`Use ${name} on…`}>
    <h4>Use {name} on…</h4>
    <button type="button" className="btn" onClick={onEvery}>
      <b>{EVERY[kindOf(display)]}</b><span className="ws-muted">Updates the rule and clears this display’s override.</span>
    </button>
    <button type="button" className="btn" onClick={onOnly}>
      <b>Only this display</b><span className="ws-muted">Keeps the rule for the others.</span>
    </button>
    <button type="button" className="btn sm" onClick={onCancel}>Cancel</button>
  </div>;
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

export function UsedBefore({ kept, presets, rules, choose }: {
  kept: { id: string; name: string; preset?: string; builtIn?: boolean; kind?: string }[];
  presets: BarPresetSummary[];
  rules?: BarPresetRules;
  choose: (id: string, preset: string) => void;
}) {
  if (kept.length === 0) return null;
  const nameOf = (id: string | undefined) => presets.find((preset) => preset.id === id)?.name ?? id;
  // Follow rule names the rule for the kind Nimble last saw the display as.
  const follow = (display: { builtIn?: boolean; kind?: string }) => {
    const kind = (display.kind && rules && display.kind in rules ? display.kind : display.builtIn ? "notched" : "external") as Kind;
    const rule = nameOf(rules?.[kind]);
    return rule ? `Follow rule · ${rule}` : "Follow rule";
  };
  return (
    <section className="wp-used-before" aria-label="Used before">
      <h3>Used before</h3>
      <ul>
        {kept.map((display) => <li key={display.id}>
          <span className="ws-muted">{display.name}</span>{display.builtIn && <span className="badge">Closed</span>}
          <Dropdown label={`Preset for ${display.name}`} className="fit" value={display.preset ?? ""}
            options={[{ value: "", label: follow(display) },
              ...presets.map((preset) => ({ value: preset.id, label: preset.name }))]}
            onChange={(preset) => choose(display.id, preset)} />
        </li>)}
      </ul>
    </section>
  );
}
