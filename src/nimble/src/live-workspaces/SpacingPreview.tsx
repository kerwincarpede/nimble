import type { Platform } from "../runtime/types";
import { accordionPreview, type SampleWindow } from "./accordionPreview";
import type { WorkspaceLayout } from "./api";
import type { besideDisplay } from "./map/layout";
import { stripWindows, WINDOWS_IN_MAIN, type Scrolling, type StripWindow } from "./scrolling";
import { peekText } from "./scrollingText";
import { bounded, SIDES, type DisplayInfo, type Gaps } from "./tiling";
import { isPortrait, transpose, zoneFrame, zoneGeometry } from "./zones/geometry";
import type { ZoneLayout } from "./zones/presets";
import { spacedGaps } from "./zones/spacing";

export default function SpacingPreview({ display, gaps, layout, offset, front, zones, scrolling, beside, platform }: {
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
