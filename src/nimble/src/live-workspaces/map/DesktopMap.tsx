import { Fragment, useLayoutEffect, useRef, useState, type CSSProperties, type DragEvent } from "react";
import { Switch } from "../../app/controls";
import type { BarPreview, BarSettingsStatus, FocusStyle } from "../../bar/api";
import { markColor, markOffset, type ThemeAccent } from "../../focus/highlight";
import "../../focus/focus.css";
import { BarMiniature } from "../bar-page/BarMiniature";
import type { ManagementStatus, NamedWorkspace } from "../api";
import { workspaceLabels } from "../labels";
import { compositorSilent, gnomeExtensionOff } from "../managementState";
import type { Page } from "../page";
import { displayState, firstConnected, plateStyle } from "../presentation";
import { scrollingFor, WINDOWS_IN_MAIN } from "../scrolling";
import { allDisplays, effectiveGaps, type TilingSettings } from "../tiling";
import { layoutTitle, resolveZones } from "../zones/settings";
import {
  accordionOffset, AWAY_SIZE, BAR_POINTS, barMagnify, barRoom, besideDisplay, displaySize, fitDisplays, freeArea, inOrder, mapZones, MAX_DRAWN, scrollingFrames, windowFrames, type Rect, type Size,
} from "./layout";
import type { NotConnected } from "./remembered";

export interface DesktopMapProps {
  status: ManagementStatus;
  rows: NamedWorkspace[];
  tiling: TilingSettings | null;
  selected: string | null;
  workspace?: string | null;
  /** The bar settings, or null where the map draws no bar. */
  bar: BarSettingsStatus | null;
  away?: NotConnected[];
  showAway?: boolean;
  onShowAway?: (show: boolean) => void;
  onOpen: (page: Page) => void;
  onMove?: (workspace: string, display: string) => void;
  labels?: Record<string, { text: string; tag?: string }>;
  shelf?: boolean;
  bareWhenOff?: boolean;
  fitPage?: boolean;
  /** The most pixels tall the tallest display may be drawn. */
  tallest?: number;
  focus?: { look: FocusStyle; accent: ThemeAccent } | null;
}

const DEFAULT_ROOM = { board: 900, page: 700, limit: Infinity };

const place = ({ x, y, width, height }: Rect): CSSProperties => ({ left: `${x}%`, top: `${y}%`, width: `${width}%`, height: `${height}%` });
const percent = ({ x, y, width, height }: Rect, size: Size): Rect =>
  ({ x: x * 100 / size.width, y: y * 100 / size.height, width: width * 100 / size.width, height: height * 100 / size.height });

type Display = ManagementStatus["displays"][number];
type Shown = { row: NamedWorkspace; index: number; plate: string; at: ReturnType<typeof displayState> };

const inside = ({ x, y, width, height }: Rect, room: number): CSSProperties => ({
  left: `calc(${x}% + ${room}px)`, top: `calc(${y}% + ${room}px)`, width: `calc(${width}% - ${room * 2}px)`, height: `calc(${height}% - ${room * 2}px)`,
});

function drawnLook(look: FocusStyle): FocusStyle & { roundness: number } {
  return { ...look, width: 1 + look.width * .45, roundness: look.roundness === "auto" ? 4 : look.roundness * .3 };
}

function ThemeFocusMark({ frame, look, accent, desk }: { frame: Rect; look: ReturnType<typeof drawnLook>; accent: ThemeAccent; desk: string | null }) {
  return <span className={`hl-mark hl-${look.mark}`} data-testid="map-focus" aria-hidden="true" style={{
    ...place(frame), "--hl-color": markColor(look.color, accent, desk), "--hl-w": `${look.width}px`, "--hl-r": `${look.roundness + markOffset(look)}px`,
    "--hl-o": look.opacity / 100, "--hl-blend": look.blend / 100,
  } as CSSProperties} />;
}

function Windows({ display, area, showing, live, focused, paused, status, tiling, known, resolved, focus }: {
  display: Display;
  area: Size;
  showing: Shown | undefined;
  live: boolean;
  focused: boolean;
  paused: boolean;
  status: ManagementStatus;
  tiling: TilingSettings | null;
  known: ReturnType<typeof allDisplays>;
  resolved: ReturnType<typeof resolveZones>;
  focus: DesktopMapProps["focus"];
}) {
  const state = live ? showing?.at.state : undefined;
  const { layout: saved, zones } = resolved;
  const layout = state?.activeLayout ?? saved;
  const open = live ? state?.apps ?? (showing ? [] : undefined) : undefined;
  const sample = focus !== undefined && !open?.length;
  const apps = sample ? undefined : open;
  const size = displaySize(display);
  const count = apps?.length ?? (size.height > size.width || display.builtIn ? 2 : 3);
  const look = focus ? drawnLook(focus.look) : null;
  const desk = showing ? String(plateStyle(showing.row.color, showing.index).background) : null;
  const drawn = (key: string, frame: Rect, app: string | undefined, extra: number, front: boolean) => {
    const marked = front && look && focus;
    const room = marked ? markOffset(look) : 0;
    return (
      <Fragment key={key}>
        <span className={`dd-win${front && focused && focus === undefined ? ` focus${paused ? " paused" : ""}` : ""}`}
          style={marked ? { ...inside(frame, room), borderRadius: look.roundness } : place(frame)}>
          {apps && <span className="dd-app">{app || "Window"}{extra > 0 ? ` +${extra}` : ""}</span>}
        </span>
        {marked && <ThemeFocusMark frame={frame} look={look} accent={focus.accent} desk={desk} />}
      </Fragment>
    );
  };
  if (layout === "zones") {
    const frames = mapZones(zones, display, tiling, known);
    const occupants = sample ? undefined : state?.zoneWindows;
    let byZone: Map<string, { first: string; count: number }> | undefined;
    if (occupants) {
      byZone = new Map();
      for (const occupant of occupants) {
        const current = byZone.get(occupant.zone);
        if (current) current.count += 1;
        else byZone.set(occupant.zone, { first: occupant.app, count: 1 });
      }
    }
    return frames.map(({ id, frame }, index) => {
      const here = byZone?.get(id);
      const held = byZone ? (here?.count ?? 0) : Number(count > index) + (index === 0 ? Math.max(0, count - frames.length) : 0);
      if (!held) return <span key={id} className="dd-zone" role="img" aria-label={`Zone ${index + 1}, empty`} style={place(frame)}>{index + 1}</span>;
      return drawn(id, frame, byZone ? here?.first : apps?.[index], held - 1, occupants ? occupants[0]?.zone === id : index === 0);
    });
  }
  if (!count) return <span className="dd-empty">{showing ? `No windows on ${showing.row.name}` : "No windows"}</span>;
  if (layout === "scrolling") {
    const scrolling = scrollingFor(tiling, display, known);
    return scrollingFrames({
      area, scrolling, gaps: effectiveGaps(tiling ?? {}, display, known), centred: state?.centredApp,
      windows: apps ? count : 3 * WINDOWS_IN_MAIN[scrolling.zones], ...besideDisplay(display, status.displays),
    }).map(({ window, main, frame }) => drawn(String(window), frame, apps?.[window], 0, main));
  }
  const frames = windowFrames(area, layout, effectiveGaps(tiling ?? {}, display, known), accordionOffset(tiling), count);
  return frames.map((frame, index) => drawn(String(index), frame, apps?.[index], index === frames.length - 1 ? Math.max(0, count - MAX_DRAWN) : 0, index === 0)).reverse();
}

function thicker(room: Rect, bar: BarPreview, size: Size, magnify: number): Rect {
  switch (bar.display.layout) {
    case "rail-left": return { ...room, width: room.width * magnify };
    case "rail-right": return { ...room, x: size.width - (size.width - room.x) * magnify, width: room.width * magnify };
    case "bottom": return { ...room, y: size.height - room.height * magnify, height: room.height * magnify };
    default: return { ...room, height: room.height * magnify };
  }
}

function Bar({ display, on, bare, bars, magnify, onOpen }: {
  display: Display;
  on: boolean;
  bare: boolean;
  bars: BarPreview[];
  magnify: number;
  onOpen: DesktopMapProps["onOpen"];
}) {
  const size = displaySize(display);
  const label = on ? `Workspace bar on ${display.name}` : `Workspace bar is off on ${display.name}`;
  const button = (style?: CSSProperties) => <button type="button" className="map-part dd-bar-body" aria-label={label} title={label} style={style}
    onClick={() => onOpen({ kind: "displays", display: display.id, part: "bar" })} />;
  if (!on && bare) return null;
  if (!on) return <div className="dd-bar off" style={{ height: `${BAR_POINTS * 100 / size.height}%` }}>{button()}</div>;
  if (!bars.length) return null;
  return <>
    <div className="dd-bars"><BarMiniature size={[size.width, size.height]} bars={bars} wallpaper={false} magnify={magnify} /></div>
    {button(place(percent(thicker(barRoom(bars[0], size), bars[0], size, magnify), size)))}
  </>;
}

export default function DesktopMap({
  status, rows, tiling, selected, workspace = null, bar, away: remembered = [], showAway = false, onShowAway, onOpen, onMove, labels, shelf = true, bareWhenOff = false, fitPage = true, tallest = Infinity, focus,
}: DesktopMapProps) {
  const away = showAway ? remembered : [];
  const board = useRef<HTMLElement>(null);
  const dragging = useRef<string | null>(null);
  const [over, setOver] = useState<string | null>(null);
  const [room, setRoom] = useState(DEFAULT_ROOM);
  const drawn = useRef(0);
  const watching = useRef<{ observer: ResizeObserver; content: Element | null } | null>(null);
  useLayoutEffect(() => {
    const element = board.current;
    const page = element?.closest<HTMLElement>(".wp-main");
    if (!element || !page || typeof ResizeObserver === "undefined") return;
    const measure = () => {
      const content = element.closest<HTMLElement>(".wp-page");
      const limit = fitPage && content && drawn.current ? Math.floor(drawn.current + page.clientHeight - content.offsetHeight) : Infinity;
      const next = { board: element.clientWidth, page: page.clientHeight, limit };
      if (next.board && next.page) setRoom((current) => (current.board === next.board && current.page === next.page
        && (current.limit === next.limit || Math.abs(current.limit - next.limit) < 2) ? current : next));
    };
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    observer.observe(page);
    watching.current = { observer, content: null };
    measure();
    return () => {
      observer.disconnect();
      watching.current = null;
    };
  }, [fitPage]);

  const displays = inOrder(status.displays);
  const sizes = [...displays.map(displaySize), ...away.map(() => AWAY_SIZE)];
  const { gap, widths, room: each, height: drawnHeight } = fitDisplays(sizes, room.board, room.page, Math.min(room.limit, tallest));
  useLayoutEffect(() => {
    drawn.current = drawnHeight;
    const watch = watching.current;
    const content = board.current?.closest(".wp-page") ?? null;
    if (!watch || content === watch.content) return;
    if (watch.content) watch.observer.unobserve(watch.content);
    if (content) watch.observer.observe(content);
    watch.content = content;
  });
  const known = allDisplays(status.displays, status.knownDisplays);
  const many = sizes.length > 1;
  const plates = workspaceLabels(rows);
  const shown = rows.map((row, index): Shown => ({ row, index, plate: plates[index], at: displayState(row, status) })).filter(({ at }) => !at.hidden);
  const live = status.ownership === "manager" && !!status.enabled && !!status.workspaces?.some((state) => state.apps !== undefined);
  const focusedOn = status.workspaces?.find((state) => state.focused)?.displayId;
  const focusDisplay = displays.find(({ id }) => id === focusedOn) ?? displays.find(({ primary }) => primary) ?? displays[0];

  const drop = (display: string) => onMove && {
    onDragOver: (event: DragEvent) => {
      if (!dragging.current) return;
      event.preventDefault();
      setOver(display);
    },
    onDragLeave: (event: DragEvent) => {
      if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOver(null);
    },
    onDrop: (event: DragEvent) => {
      event.preventDefault();
      const name = dragging.current;
      dragging.current = null;
      setOver(null);
      if (name && !shown.some(({ row, at }) => row.name === name && at.display?.id === display && !at.fallback)) onMove(name, display);
    },
  };
  const chip = ({ row, index, plate }: Shown, waiting: boolean) => {
    const name = row.name === plate ? "" : row.name;
    const label = `${name ? `${name}, ` : ""}Workspace ${plate}${waiting ? ", waiting" : ""}`;
    const movable = !!onMove && !waiting && displays.length > 1;
    return (
      <li key={row.name} draggable={movable}
        onDragStart={(event) => {
          dragging.current = row.name;
          event.dataTransfer.effectAllowed = "move";
          event.dataTransfer.setData("text/plain", row.name);
        }}
        onDragEnd={() => { dragging.current = null; setOver(null); }}>
        <button type="button" className="map-part map-chip" aria-label={label} title={movable ? `${row.name} · drag to another display to move it` : row.name}
          aria-pressed={row.name === workspace && !waiting} onClick={() => onOpen({ kind: "workspace", workspace: row.name, index })}>
          <span className="ws-plate small" style={plateStyle(row.color, index)}>{plate}</span>{name}
        </button>
      </li>
    );
  };
  const spare = Math.max(0, each * sizes.length - widths.reduce((sum, width) => sum + width, 0)) / Math.max(1, sizes.length);
  const frame = (index: number): CSSProperties => ({ maxWidth: Math.floor(widths[index] + spare) });
  const mark = (id: string) => `${many && selected !== null ? (id === selected ? " on" : focus === undefined ? " dim" : "") : ""}${over === id ? " drop" : ""}`;

  const row = (
    <div className="dk-row" style={{ gap }}>
      {displays.map((display, index) => {
        const size = displaySize(display);
        const here = shown.filter(({ at }) => at.display?.id === display.id);
        const active = here.find(({ at }) => at.state?.focused) ?? here.find(({ at }) => at.state?.active);
        const chosen = workspace ? here.find(({ row }) => row.name === workspace) : undefined;
        const showing = chosen ?? active;
        const barHere = bar?.displays.find(({ id }) => id === display.id);
        const bars = bar?.enabled ? barHere?.bars ?? [] : [];
        const magnify = barMagnify(bars, size, widths[index] / size.width);
        const free = freeArea(display, bar?.enabled ? bars : null, magnify);
        const resolved = resolveZones({ workspace: showing?.row.name ?? null, display: display.id }, tiling, rows, known);
        const { layout } = resolved;
        const label = `${display.name}${display.primary ? ", main display" : ""}`;
        return (
          <div key={display.id} className={`dk-disp${mark(display.id)}`} style={frame(index)} {...drop(display.id)}>
            <div className="dk-draw" style={{ width: widths[index] }}>
              <div className={`dd${display.builtIn ? " laptop" : ""}`} style={{ aspectRatio: `${size.width} / ${size.height}` }}>
                <button type="button" className="map-part dd-bezel" aria-label={label} title={display.name}
                  aria-pressed={display.id === selected && !workspace} onClick={() => onOpen({ kind: "displays", display: display.id })} />
                <div className="dd-screen">
                  {barHere?.notched && !bars.length && <span className="dd-notch" />}
                  {bar && <Bar display={display} on={bar.enabled} bare={bareWhenOff} bars={bars} magnify={magnify} onOpen={onOpen} />}
                  <div className="dd-area" style={place({
                    x: free.x * 100 / size.width, y: free.y * 100 / size.height, width: free.width * 100 / size.width, height: free.height * 100 / size.height,
                  })}>
                    <Windows display={display} area={free} showing={showing} live={live} status={status} tiling={tiling}
                      known={known} resolved={resolved}
                      focused={display === focusDisplay && showing === active} paused={!!status.paused} focus={focus} />
                  </div>
                </div>
              </div>
              {display.builtIn ? <span className="dd-base" aria-hidden="true" /> : <span className="dd-stand" aria-hidden="true"><i /><b /></span>}
            </div>
            <div className="dk-label"><strong>{display.name}</strong>{display.primary && <span className="map-tag">Main</span>}
              <small>{labels?.[display.id]?.text ?? layoutTitle((live ? showing?.at.state?.activeLayout : undefined) ?? layout)}</small>
              {labels?.[display.id]?.tag && <span className="map-tag warn">{labels[display.id].tag}</span>}</div>
            {shelf && <ul className="map-shelf" aria-label={`Workspaces on ${display.name}`}>
              {here.length ? here.map((entry) => chip(entry, false)) : <li className="dk-none">No Workspaces</li>}
            </ul>}
          </div>
        );
      })}
      {away.map((display, offset) => {
        const index = displays.length + offset;
        const waiting = shown.filter(({ row }) => display.workspaces.includes(row.name) && !firstConnected(row.displays, status.displays));
        return (
          <div key={display.id} className={`dk-disp away${mark(display.id)}`} style={frame(index)}>
            <div className="dk-draw" style={{ width: widths[index] }}>
              <button type="button" className="map-part dd away" style={{ aspectRatio: `${AWAY_SIZE.width} / ${AWAY_SIZE.height}` }}
                aria-label={`${display.name}, not connected`} aria-pressed={display.id === selected && !workspace}
                onClick={() => onOpen({ kind: "displays", display: display.id })}>Not connected</button>
            </div>
            <div className="dk-label"><strong>{display.name}</strong></div>
            <ul className="map-shelf" aria-label={`Waiting for ${display.name}`}>{waiting.map((entry) => chip(entry, true))}</ul>
          </div>
        );
      })}
    </div>
  );

  return (
    <section ref={board} className={`dk-board${remembered.length > 0 && onShowAway ? " has-tools" : ""}`} aria-label="Your displays">
      {remembered.length > 0 && onShowAway && <label className="dk-tools">
        <span>Show disconnected{showAway ? "" : ` (${remembered.length})`}</span>
        <Switch label="Show disconnected displays" checked={showAway} onChange={onShowAway} />
      </label>}
      {!sizes.length && <p className="ws-muted dk-none">{gnomeExtensionOff(status) ? "Turn on Nimble’s GNOME extension to see your displays." : compositorSilent(status) ? "Your displays appear here once your desktop answers Nimble." : "No connected displays were reported."}</p>}
      {row}
    </section>
  );
}
