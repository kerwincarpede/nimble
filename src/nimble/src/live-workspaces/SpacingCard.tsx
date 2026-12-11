import { useState } from "react";
import { Segmented, Switch } from "../app/controls";
import Dropdown from "../app/Dropdown";
import { useHost } from "../app/platform";
import type { Platform } from "../runtime/types";
import { accordionPreview, SAMPLE_WINDOWS, type SampleWindow } from "./accordionPreview";
import { isPortrait, transpose, zoneFrame, zoneGeometry } from "./zones/geometry";
import { spacedGaps } from "./zones/spacing";
import type { ZoneLayout } from "./zones/presets";
import { layoutTitle, resolveZones } from "./zones/settings";
import type { WorkspaceLayout } from "./api";
import { besideDisplay, displayLayout } from "./map/layout";
import { scrollingFor, scrollingSettings, stripWindows, WINDOWS_IN_MAIN, type Scrolling, type StripWindow } from "./scrolling";
import { peekText } from "./scrollingText";
import { Card } from "./PageParts";
import { NumberField, type SetupProps } from "./SetupControls";
import {
  allDisplays, DEFAULT_ACCORDION, LAYOUT_CHOICES, SIDES, bounded, effectiveGaps, hasOwnGaps, innerAxes, linkInner, linkOuter, linked, outerSides, setGap,
  type DisplayInfo, type Gaps, type TilingSettings,
} from "./tiling";

const SIDE_NAMES = { top: "Top", bottom: "Bottom", left: "Left", right: "Right" } as const;

function SpacingPreview({ display, gaps, layout, offset, front, zones, scrolling, beside, platform }: {
  display: DisplayInfo | undefined;
  gaps: Gaps;
  layout: WorkspaceLayout;
  offset: number;
  front: SampleWindow;
  zones: ZoneLayout;
  scrolling: Scrolling;
  beside: ReturnType<typeof besideDisplay>;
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
  const strip = stripWindows({ area: free, gaps: { ...gaps, ...edges }, scrolling, windows: 3 * WINDOWS_IN_MAIN[scrolling.zones], centre: 1, ...beside });
  const stripTile = ({ window, distance, x, y, width, height }: StripWindow) => (
    <rect key={window} className={`ws-preview-tile ${distance ? "back" : "front"}`} x={free.x + x} y={free.y + y} width={width} height={height} rx={radius} />
  );
  const described = layout === "accordion"
    ? `${display?.name ?? "Display"} with gaps: Accordion, ${offset} offset, ${top} top, ${bottom} bottom, ${left} left, ${right} right. Window ${front} in front.`
    : layout === "scrolling" ? `${display?.name ?? "Display"} with gaps: Scrolling, ${peekText(scrolling.peek, isPortrait(display))}, ${gaps.horizontal} side by side, ${gaps.vertical} stacked, ${top} top, ${bottom} bottom, ${left} left, ${right} right`
    : layout === "zones" ? `${display?.name ?? "Display"} with ${zones.name} zones and ${gaps.horizontal} side by side, ${gaps.vertical} stacked`
    : `${display?.name ?? "Display"} with gaps: ${gaps.horizontal} side by side, ${gaps.vertical} stacked, ${top} top, ${bottom} bottom, ${left} left, ${right} right`;
  const barDescription = available ? ". Workspace bar space reserved." : "";
  const systemDescription = systemBottomInset > 0 ? `${available ? " " : ". "}macOS reserves ${systemBottomInset} pt at the bottom.` : "";
  return (
    <div className={`ws-preview${displayHeight > width ? " portrait" : ""}`} role="img" aria-label={`${described}${barDescription}${systemDescription}`}>
      {SIDES.map((side) => <span key={side} className={`ws-preview-edge ${side}`}>{edges[side]} {side}</span>)}
      <svg viewBox={`0 0 ${width} ${displayHeight}`} aria-hidden="true">
        <rect className={showReservations ? "ws-preview-screen reserved" : "ws-preview-screen"} x={0} y={0} width={width} height={displayHeight} rx={width / 80} />
        {showReservations && <rect className="ws-preview-screen" {...free} rx={width / 80} />}
        {layout === "accordion" ? accordionPreview(area, offset, front).map(({ window, frame }) => (
          <rect key={window} className={`ws-preview-tile ${window === front ? "front" : "back"}`} {...frame} rx={radius} />
        )) : layout === "scrolling" ? <>{strip.filter(({ distance }) => distance !== 0).map(stripTile)}{strip.filter(({ distance }) => distance === 0).map(stripTile)}</> : layout === "zones" ? zones.zones.map((zone) => {
          const frame = zoneFrame(isPortrait(display) ? transpose(zone) : zone, zoneGeometry(display, spacedGaps(gaps, zones.spacing)));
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

export default function SpacingCard({ snapshot, disabled, save }: Omit<SetupProps, "saveStatus">) {
  const { platform } = useHost();
  const tiling: TilingSettings = snapshot.tiling ?? {};
  const displays: DisplayInfo[] = snapshot.status.displays;
  const known = allDisplays(displays, snapshot.status.knownDisplays);
  const [chosen, setChosen] = useState<string | null>(null);
  const [previewMode, setPreviewMode] = useState<WorkspaceLayout | "default">("default");
  const [front, setFront] = useState<SampleWindow>("2");
  const shown = displays.find((display) => display.id === chosen) ?? displays.find((display) => display.primary) ?? displays[0];
  const inner = innerAxes(tiling.inner);
  const outer = outerSides(tiling.outer);
  const innerLinked = linked(tiling.inner);
  const outerLinked = linked(tiling.outer);
  const setGlobal = (field: keyof Gaps) => (value: number | null) => value !== null && void save((current) => setGap(current, field, value));
  const defaultLayout = displayLayout(tiling, shown, known).layout;
  const layout = previewMode === "default" ? defaultLayout : previewMode;
  const offset = tiling.accordionPadding ?? DEFAULT_ACCORDION;

  return (
    <Card id="ws-spacing" title="Spacing" note="In points">
      <div className="wp-spacing">
        <div className="wp-spacing-preview">
          <div className="wp-preview-tools">
            <Dropdown label="Preview display" className="sm" value={shown?.id ?? ""} onChange={setChosen} disabled={!displays.length} placeholder="No displays reported"
              options={displays.map((display) => ({ value: display.id, label: display.name, detail: display.primary ? "Main" : undefined }))} />
            <Dropdown label="Preview layout" className="sm" value={previewMode} onChange={(value) => {
              setPreviewMode(LAYOUT_CHOICES.find((choice) => choice.value === value)?.value ?? "default");
            }} options={[
              { value: "default", label: "Display default", detail: layoutTitle(defaultLayout) },
              ...LAYOUT_CHOICES.map(({ value, title }) => ({ value, label: title })),
            ]} />
          </div>
          <SpacingPreview display={shown} gaps={effectiveGaps(tiling, shown, known)} layout={layout} offset={offset} front={front} platform={platform}
            scrolling={shown ? scrollingFor(tiling, shown, known) : scrollingSettings(tiling)} beside={besideDisplay(shown, displays)}
            zones={resolveZones({ workspace: null, display: shown?.id ?? null }, tiling, snapshot.workspaces, known).zones} />
          {layout === "accordion" && <div className="wp-field">
            <span>Bring a sample window to the front</span>
            <Segmented<SampleWindow> id="ws-sample-window" label="Front sample window" size="sm" value={front} onChange={setFront}
              options={SAMPLE_WINDOWS.map((window) => ({ value: window, label: `Window ${window}` }))} />
          </div>}
          {shown && hasOwnGaps(tiling, shown, known) && <p className="ws-muted">{shown.name} has its own spacing, shown here.</p>}
          {platform === "macos" && !!shown?.systemBottomInset && <p className="ws-muted">
            macOS reserves {shown.systemBottomInset} pt below the usable area in addition to your bottom gap.
            If you use a hidden Dock and the gap looks too large, try turning <strong>Automatically hide and show the Dock</strong> off and back on in <strong>System Settings → Desktop &amp; Dock</strong>.
          </p>}
        </div>
        <div className="wp-spacing-fields">
          <div className="wp-sub-h"><h3>Between windows</h3>
            <div className="ws-toggle"><Switch label="Same both ways" checked={innerLinked} disabled={disabled} onChange={(on) => void save((current) => linkInner(current, on))} /><span aria-hidden="true">Same both ways</span></div>
          </div>
          <div className="ws-gap-row">
            {innerLinked
              ? <NumberField label="Between windows" hideLabel value={inner.horizontal} disabled={disabled} onCommit={setGlobal("horizontal")} />
              : <>
                <NumberField label="Side by side" value={inner.horizontal} disabled={disabled} onCommit={setGlobal("horizontal")} />
                <NumberField label="Stacked" value={inner.vertical} disabled={disabled} onCommit={setGlobal("vertical")} />
              </>}
          </div>
          <div className="wp-sub-h"><h3>Around the edge</h3>
            <div className="ws-toggle"><Switch label="Same on every side" checked={outerLinked} disabled={disabled} onChange={(on) => void save((current) => linkOuter(current, on))} /><span aria-hidden="true">Same on every side</span></div>
          </div>
          {outerLinked
            ? <NumberField label="Around the edge" hideLabel value={outer.top} disabled={disabled} onCommit={setGlobal("top")} />
            : <div className="ws-edges">
              {SIDES.map((side) => <div key={side} className={`ws-edge ${side}`}>
                <NumberField label={SIDE_NAMES[side]} value={outer[side]} disabled={disabled} onCommit={setGlobal(side)} />
              </div>)}
              <div className="ws-edge screen" aria-hidden="true">Screen</div>
            </div>}
          <div className="wp-sub-h"><h3>Accordion offset</h3></div>
          <NumberField label="Accordion offset" hideLabel value={offset} disabled={disabled}
            onCommit={(value) => value !== null && void save((current) => ({ ...current, accordionPadding: value }))} />
          <small className="ws-muted">How much of the windows behind peeks out</small>
        </div>
      </div>
    </Card>
  );
}
