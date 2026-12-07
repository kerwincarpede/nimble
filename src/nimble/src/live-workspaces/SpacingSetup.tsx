import { useId, useState } from "react";
import { Segmented, Switch } from "../app/controls";
import { useHost } from "../app/platform";
import type { Platform } from "../runtime/types";
import { accordionPreview, SAMPLE_WINDOWS, type SampleWindow } from "./accordionPreview";
import { isPortrait, transpose, zoneFrame, zoneGeometry } from "./zones/geometry";
import type { ZoneLayout } from "./zones/presets";
import { layoutTitle, resolveZones } from "./zones/settings";
import type { WorkspaceLayout } from "./api";
import { displayLayout } from "./map/layout";
import { NumberField, type SetupProps } from "./SetupControls";
import {
  allDisplays, DEFAULT_ACCORDION, SIDES, bounded, clearDisplayGaps, clearDisplayGapsAt, effectiveGaps, findRule, hasOwnGaps,
  innerAxes, linkInner, linkOuter, linked, outerSides, ownValues, ruleFor, setDisplayGap, setGap,
  type DisplayInfo, type Gaps, type TilingSettings,
} from "./tiling";

const SIDE_NAMES = { top: "Top", bottom: "Bottom", left: "Left", right: "Right" } as const;
const COLUMNS: [keyof Gaps, string][] = [
  ["horizontal", "Side by side"], ["vertical", "Stacked"],
  ["top", "Top"], ["bottom", "Bottom"], ["left", "Left"], ["right", "Right"],
];

function SpacingPreview({ display, gaps, layout, offset, front, zones, platform }: {
  display: DisplayInfo | undefined;
  gaps: Gaps;
  layout: WorkspaceLayout;
  offset: number;
  front: SampleWindow;
  zones: ZoneLayout;
  platform: Platform;
}) {
  const work = display?.workArea;
  const width = work?.width || 1600;
  const height = work?.height || 900;
  const available = work && display?.availableArea;
  const systemBottomInset = platform === "macos" ? (display?.systemBottomInset ?? 0) : 0;
  const showReservations = !!available || systemBottomInset > 0;
  const displayHeight = height + systemBottomInset;
  const free = available && work
    ? { ...available, x: available.x - work.x, y: available.y - work.y }
    : { x: 0, y: 0, width, height };
  const [top, bottom] = bounded(gaps.top, gaps.bottom, free.height);
  const [left, right] = bounded(gaps.left, gaps.right, free.width);
  const area = { x: free.x + left, y: free.y + top, width: Math.max(0, free.width - left - right), height: Math.max(0, free.height - top - bottom) };
  const column = Math.max(0, (area.width - gaps.horizontal) / 2);
  const row = Math.max(0, (area.height - gaps.vertical) / 2);
  const radius = width / 160;
  const label = (x: number, y: number, text: string) => (
    <text x={x} y={y} className="ws-gap-label" textAnchor="middle" dominantBaseline="middle" fontSize={Math.max(width, height) / 32}>{text}</text>
  );
  const edges = { top, bottom, left, right };
  const described = layout === "accordion"
    ? `${display?.name ?? "Display"} with gaps: Accordion, ${offset} offset, ${top} top, ${bottom} bottom, ${left} left, ${right} right. Window ${front} in front.`
    : layout === "zones" ? `${display?.name ?? "Display"} with ${zones.name} zones and ${gaps.horizontal} side by side, ${gaps.vertical} stacked`
    : `${display?.name ?? "Display"} with gaps: ${gaps.horizontal} side by side, ${gaps.vertical} stacked, ${top} top, ${bottom} bottom, ${left} left, ${right} right`;
  const barDescription = available ? ". Workspace bar space reserved." : "";
  const systemDescription = systemBottomInset > 0 ? `${available ? " " : ". "}macOS reserves ${systemBottomInset} pt at the bottom.` : "";
  return (
    <div className="ws-preview" role="img" aria-label={`${described}${barDescription}${systemDescription}`}>
      {SIDES.map((side) => <span key={side} className={`ws-preview-edge ${side}`}>{edges[side]} {side}</span>)}
      <svg viewBox={`0 0 ${width} ${displayHeight}`} aria-hidden="true">
        <rect className={showReservations ? "ws-preview-screen reserved" : "ws-preview-screen"} x={0} y={0} width={width} height={displayHeight} rx={width / 80} />
        {showReservations && <rect className="ws-preview-screen" {...free} rx={width / 80} />}
        {layout === "accordion" ? accordionPreview(area, offset, front).map(({ window, frame }) => (
          <rect key={window} className={`ws-preview-tile ${window === front ? "front" : "back"}`} {...frame} rx={radius} />
        )) : layout === "zones" ? zones.zones.map((zone) => {
          const frame = zoneFrame(isPortrait(display) ? transpose(zone) : zone, zoneGeometry(display, gaps));
          return <rect key={zone.id} className="ws-preview-tile" x={frame.x - (work?.x ?? 0)} y={frame.y - (work?.y ?? 0)}
            width={frame.width} height={frame.height} rx={radius} />;
        }) : <>
          <rect className="ws-preview-tile" x={area.x} y={area.y} width={column} height={area.height} rx={radius} />
          <rect className="ws-preview-tile" x={area.x + column + gaps.horizontal} y={area.y} width={column} height={row} rx={radius} />
          <rect className="ws-preview-tile" x={area.x + column + gaps.horizontal} y={area.y + row + gaps.vertical} width={column} height={row} rx={radius} />
          {label(area.x + column + gaps.horizontal / 2, area.y + area.height / 2, String(gaps.horizontal))}
          {label(area.x + column + gaps.horizontal + column / 2, area.y + row + gaps.vertical / 2, String(gaps.vertical))}
        </>}
      </svg>
    </div>
  );
}

function summary(gaps: Gaps): string {
  const between = gaps.horizontal === gaps.vertical ? `${gaps.horizontal} between` : `${gaps.horizontal} side by side · ${gaps.vertical} stacked`;
  const edges = SIDES.every((side) => gaps[side] === gaps.top) ? `${gaps.top} around the edge` : SIDES.map((side) => `${gaps[side]} ${side}`).join(" · ");
  return `${between} · ${edges}`;
}

export default function SpacingSetup({ snapshot, disabled, save, saveStatus }: SetupProps) {
  const { platform } = useHost();
  const tiling: TilingSettings = snapshot.tiling ?? {};
  const displays: DisplayInfo[] = snapshot.status.displays;
  const known = allDisplays(displays, snapshot.status.knownDisplays);
  const rules = tiling.displays ?? [];
  const [chosen, setChosen] = useState<string | null>(null);
  const [editing, setEditing] = useState<Set<string>>(() => new Set());
  const editSpacing = (id: string, open: boolean) => setEditing((current) => {
    const next = new Set(current);
    if (open) next.add(id);
    else next.delete(id);
    return next;
  });
  const [previewMode, setPreviewMode] = useState<WorkspaceLayout | "default">("default");
  const [front, setFront] = useState<SampleWindow>("2");
  const previewId = useId();
  const shown = displays.find((display) => display.id === chosen) ?? displays.find((display) => display.primary) ?? displays[0];
  const gaps = effectiveGaps(tiling, shown, known);
  const inner = innerAxes(tiling.inner);
  const outer = outerSides(tiling.outer);
  const innerLinked = linked(tiling.inner);
  const outerLinked = linked(tiling.outer);
  const shownHasGaps = shown && hasOwnGaps(tiling, shown, known);
  const setGlobal = (field: keyof Gaps) => (value: number | null) => value !== null && void save((current) => setGap(current, field, value));
  const defaultLayout = displayLayout(tiling, shown, known).layout;
  const layout = previewMode === "default" ? defaultLayout : previewMode;
  const offset = tiling.accordionPadding ?? DEFAULT_ACCORDION;
  const shared = effectiveGaps({ ...tiling, displays: [] }, undefined, known);
  const away = rules.map((rule, index) => ({ rule, index, own: ownValues(rule) }))
    .filter(({ index, own }) => Object.keys(own).length && !displays.some((display) => ruleFor(rules, display, known) === index));

  return (
    <>
      <header>
        <h2>Spacing</h2>
        {saveStatus}
      </header>
      <p className="ws-muted">In points. Changes apply within a second while Nimble manages windows.</p>
      <section className="ws-card ws-preview-card" aria-labelledby={previewId}>
        <div className="ws-field">
          <span id={previewId}>Preview</span>
          <select aria-label="Preview display" value={shown?.id ?? ""} onChange={(event) => setChosen(event.currentTarget.value)} disabled={!displays.length}>
            {displays.map((display) => <option key={display.id} value={display.id}>{display.name}{display.primary ? " · Main" : ""}</option>)}
            {!displays.length && <option value="">No displays reported</option>}
          </select>
        </div>
        <label className="ws-field">
          <span>Preview layout</span>
          <select value={previewMode} onChange={(event) => {
            const value = event.currentTarget.value;
            setPreviewMode(value === "tiles" || value === "accordion" || value === "zones" ? value : "default");
          }}>
            <option value="default">Display default · {layoutTitle(defaultLayout)}</option>
            <option value="tiles">Tiles</option>
            <option value="accordion">Accordion</option>
            <option value="zones">Zones</option>
          </select>
        </label>
        <SpacingPreview display={shown} gaps={gaps} layout={layout} offset={offset} front={front} platform={platform}
          zones={resolveZones({ workspace: null, display: shown?.id ?? null }, tiling, snapshot.workspaces, known).zones} />
        {layout === "accordion" && <div className="ws-field">
          <span>Bring a sample window to the front</span>
          <Segmented<SampleWindow> id={previewId} label="Front sample window" value={front} onChange={setFront}
            options={SAMPLE_WINDOWS.map((window) => ({ value: window, label: `Window ${window}` }))} />
        </div>}
        {platform === "macos" && !!shown?.systemBottomInset && <p className="ws-muted">
          macOS reserves {shown.systemBottomInset} pt below the usable area in addition to your bottom gap.
          If you use a hidden Dock and the gap looks too large, try turning <strong>Automatically hide and show the Dock</strong> off and back on in <strong>System Settings → Desktop &amp; Dock</strong>.
        </p>}
        <p className="ws-muted">
          {shownHasGaps ? `${shown.name} has its own spacing. ` : "This preview uses the shared spacing. "}
          This preview doesn’t move your windows or save a layout.
        </p>
      </section>
      <section className="ws-card" aria-labelledby="ws-accordion-title">
        <h3 id="ws-accordion-title" tabIndex={-1}>Accordion offset</h3>
        <p className="ws-muted">How much of the windows behind peeks out. This setting applies to all Accordion groups.</p>
        <NumberField label="Accordion offset" hideLabel value={offset} disabled={disabled}
          onCommit={(value) => value !== null && void save((current) => ({ ...current, accordionPadding: value }))} />
      </section>
      <section className="ws-card" aria-labelledby="ws-between-title">
        <h3 id="ws-between-title">Between windows</h3>
        <p className="ws-muted">Used by Tiles and Zones, including tiled groups inside an Accordion.</p>
        <div className="ws-toggle"><Switch label="Same both ways" checked={innerLinked} disabled={disabled} onChange={(on) => void save((current) => linkInner(current, on))} /> <span aria-hidden="true">Same both ways</span></div>
        <div className="ws-gap-row">
          {innerLinked
            ? <NumberField label="Between windows" value={inner.horizontal} disabled={disabled} onCommit={setGlobal("horizontal")} />
            : <>
              <NumberField label="Side by side" value={inner.horizontal} disabled={disabled} onCommit={setGlobal("horizontal")} />
              <NumberField label="Stacked" value={inner.vertical} disabled={disabled} onCommit={setGlobal("vertical")} />
            </>}
        </div>
      </section>
      <section className="ws-card" aria-labelledby="ws-edge-title">
        <h3 id="ws-edge-title">Around the edge</h3>
        <div className="ws-toggle"><Switch label="Same on every side" checked={outerLinked} disabled={disabled} onChange={(on) => void save((current) => linkOuter(current, on))} /> <span aria-hidden="true">Same on every side</span></div>
        {outerLinked
          ? <NumberField label="Around the edge" value={outer.top} disabled={disabled} onCommit={setGlobal("top")} />
          : <div className="ws-edges">
            {SIDES.map((side) => <div key={side} className={`ws-edge ${side}`}>
              <NumberField label={SIDE_NAMES[side]} value={outer[side]} disabled={disabled} onCommit={setGlobal(side)} />
            </div>)}
            <div className="ws-edge screen" aria-hidden="true">Screen</div>
          </div>}
      </section>
      <section className="ws-card" aria-labelledby="ws-per-display-title">
        <h3 id="ws-per-display-title">Each display</h3>
        <p className="ws-muted">Window gaps start at the edges of the usable display area after the system and the Workspace bar reserve space.</p>
        <ul className="ws-displays">
          {displays.map((display) => {
            const index = ruleFor(rules, display, known);
            const rule = rules[index];
            const own = rule ? ownValues(rule) : {};
            const hasGaps = Object.keys(own).length > 0;
            const expanded = hasGaps || editing.has(display.id);
            const effective = effectiveGaps(tiling, display, known);
            return (
              <li key={display.id} className="ws-display">
                <div className="ws-display-head">
                  <span><strong>{display.name}</strong><small className="ws-muted">{display.primary ? "Main · " : ""}{hasGaps ? "Own spacing" : "Shared spacing"}</small></span>
                  <Switch label={`Own spacing for ${display.name}`} checked={expanded} disabled={disabled}
                    onChange={(on) => {
                      editSpacing(display.id, on);
                      if (!on) void save((current) => clearDisplayGaps(current, display, known));
                    }} />
                </div>
                {expanded
                  ? <div className="ws-display-fields">
                    {COLUMNS.map(([field, column]) => (
                      <NumberField key={field} label={column} accessibleName={`${display.name} ${column}`} unit="" optional bold={own[field] !== undefined}
                        value={own[field]} placeholder={shared[field]} disabled={disabled}
                        onCommit={(value) => {
                          editSpacing(display.id, true);
                          void save((current) => setDisplayGap(current, display, known, field, value));
                        }} />
                    ))}
                    <small className="ws-muted">Empty fields use the shared value, shown in grey.</small>
                  </div>
                  : <small className="ws-muted">{summary(effective)}</small>}
              </li>
            );
          })}
          {away.map(({ rule, index, own }) => {
            const name = rule.name ?? (rule.id ? `ID ${rule.id}` : `Rule ${index + 1}`);
            const set = COLUMNS.filter(([field]) => own[field] !== undefined).map(([field, column]) => `${own[field]} ${column.toLowerCase()}`);
            return (
              <li key={`${rule.id ?? ""}|${rule.name ?? ""}|${index}`} className="ws-display away">
                <div className="ws-display-head">
                  <span><strong>{name}</strong><small className="ws-muted">Not connected · kept for when it is</small></span>
                  <button type="button" className="btn ghost" disabled={disabled} aria-label={`Remove ${name} spacing`}
                    onClick={() => void save((current) => clearDisplayGapsAt(current, findRule(current.displays ?? [], rule, index)))}>Remove</button>
                </div>
                <small className="ws-muted">{set.join(" · ")}</small>
              </li>
            );
          })}
        </ul>
      </section>
    </>
  );
}
