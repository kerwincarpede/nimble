import { useEffect, useRef, useState, type CSSProperties, type PointerEvent, type ReactNode } from "react";
import Menu from "../../app/Menu";
import { Icon } from "../../app/icons";
import type { Platform } from "../../runtime/types";
import type { ManagementStatus, NamedWorkspace } from "../api";
import { displayState, plateStyle } from "../presentation";
import { gnomeExtensionOff } from "../managementState";
import { BAR_PART_NAMES, type BarPart, type Selection } from "../selection";
import { allDisplays, type TilingSettings } from "../tiling";
import WorkspaceKeys from "./WorkspaceKeys";
import MapActions from "./MapActions";
import type { NotConnected } from "./remembered";
import { displayLayout, LABEL_WIDTH, mapZones, MAX_DRAWN, placeDisplays, sampleWindows } from "./layout";

import { resolveZones } from "../zones/settings";

export interface DesktopMapProps {
  status: ManagementStatus;
  rows: NamedWorkspace[];
  tiling: TilingSettings | null;
  platform: Platform;
  /** This system shows the Workspace bar. Defaults to macOS only. */
  bar?: boolean;
  selection: Selection;
  barOn: boolean;
  paused: boolean;
  onSelect: (selection: Selection) => void;
  onAction?: (selection: Selection) => void;
  /** Moves a Workspace to another display when its chip is dropped on that display's shelf. */
  onMove?: (workspace: string, display: string) => void;
  /** Remembered displays that aren't connected now. */
  away?: NotConnected[];
  /** Opens New Workspace, from a shelf's + (with its display) or a free key. */
  onCreate?: (prefill: { display?: string; digit?: string }) => void;
  hiddenReadings?: Record<string, BarPart[]>;
}

const STAGE_PADDING = 48;
const HINT_HEIGHT = 24;

const READINGS: BarPart[] = ["frontApp", "aiUsage", "cpu", "memory", "battery", "volume", "clock"];

/** What each reading shows on the map: a sample, like the windows. */
function readingText(part: BarPart, now: Date): string {
  switch (part) {
    case "frontApp": return "App";
    case "aiUsage": return "AI";
    case "cpu": return "CPU";
    case "memory": return "MEM";
    case "battery": return "100%";
    case "volume": return "VOL";
    case "clock": return `${String(now.getHours()).padStart(2, "0")}:${String(now.getMinutes()).padStart(2, "0")}`;
    default: return "";
  }
}
function same(a: Selection, b: Selection) {
  return JSON.stringify(a) === JSON.stringify(b);
}

function summary(displays: ManagementStatus["displays"]): string {
  if (!displays.length) return "";
  const main = displays.find((display) => display.primary) ?? displays[0];
  return `${displays.length} ${displays.length === 1 ? "display" : "displays"} · ${main.name} is main`;
}

export default function DesktopMap({ status, rows, tiling, platform, bar, selection, barOn, paused, onSelect, onAction = onSelect, onMove, away = [], onCreate, hiddenReadings = {} }: DesktopMapProps) {
  const board = useRef<HTMLDivElement>(null);
  const pan = useRef<{ pointer: number; x: number; y: number; left: number; top: number; moved: boolean } | null>(null);
  const panned = useRef(false);
  const [panning, setPanning] = useState(false);
  const dragging = useRef<string | null>(null);
  const [over, setOver] = useState<string | null>(null);
  const [room, setRoom] = useState({ width: 640, height: Infinity });
  const hint = !!onMove && status.displays.length > 1 && rows.length > 0;
  useEffect(() => {
    const element = board.current;
    if (!element || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(([entry]) => setRoom({
      width: Math.max(200, entry.contentRect.width - STAGE_PADDING),
      height: Math.max(120, entry.contentRect.height - STAGE_PADDING - (hint ? HINT_HEIGHT : 0)),
    }));
    observer.observe(element);
    return () => observer.disconnect();
  }, [hint]);
  const known = allDisplays(status.displays, status.knownDisplays);
  const { placed, scale, scrolls, width: canvasWidth, height: canvasHeight } = placeDisplays(status.displays, room.width, room.height);
  const startPan = (event: PointerEvent<HTMLDivElement>) => {
    const element = board.current;
    if (event.button !== 0 || !element || !scrolls) return;
    if ((event.target as Element).closest("button, a, input, [draggable='true'], [role='separator']")) return;
    pan.current = { pointer: event.pointerId, x: event.clientX, y: event.clientY, left: element.scrollLeft, top: element.scrollTop, moved: false };
    element.setPointerCapture?.(event.pointerId);
    setPanning(true);
  };
  const movePan = (event: PointerEvent<HTMLDivElement>) => {
    const current = pan.current;
    const element = board.current;
    if (!current || !element || current.pointer !== event.pointerId) return;
    const dx = event.clientX - current.x;
    const dy = event.clientY - current.y;
    if (Math.hypot(dx, dy) > 3) current.moved = true;
    element.scrollLeft = current.left - dx;
    element.scrollTop = current.top - dy;
  };
  const endPan = () => {
    panned.current = !!pan.current?.moved;
    pan.current = null;
    setPanning(false);
  };
  const now = new Date();
  const macos = platform === "macos";
  const showsBar = bar ?? macos;
  const owners = rows.map((row, index) => ({ row, index, id: displayState(row, status) }));
  const focusedOn = status.workspaces?.find((workspace) => workspace.focused)?.displayId;
  const focusDisplay = placed.find(({ display }) => display.id === focusedOn) ?? placed.find(({ display }) => display.primary) ?? placed[0];
  const live = status.ownership === "manager" && !!status.enabled && !!status.workspaces?.some((workspace) => workspace.apps !== undefined);
  const part = (label: string, value: Selection, className: string, style?: CSSProperties, content?: ReactNode) => (
    <button key={label} type="button" className={`map-part ${className}`} style={style} aria-label={label} title={label}
      aria-pressed={same(selection, value)} onClick={(event) => { event.stopPropagation(); onSelect(value); }}>{content}</button>
  );
  return (
    <section className="ws-map" aria-label="Your desktop">
      <header className="ws-map-head">
        <h2 className="ws-map-title">Your desktop</h2>
        <span className="ws-muted">{summary(status.displays)}</span>
        <div className="ws-map-tools">
          {selection.kind !== "desktop" && <button type="button" className="btn ghost sm" onClick={() => onSelect({ kind: "desktop" })}>Clear selection</button>}
          {(macos || away.length > 0) && <div className="ws-map-quick-actions">
            {macos && <WorkspaceKeys rows={rows} tiling={tiling} onSelect={onAction} onCreate={onCreate} />}
            {away.length > 0 && <Menu label="More desktop map actions" className="icon-btn" align="end" items={[
              { label: "Disconnected displays", detail: String(away.length), icon: "display", onSelect: () => onAction({ kind: "disconnected" }) },
            ]}><Icon name="more" /></Menu>}
          </div>}
        </div>
      </header>
      <div ref={board} className={`map-board${scrolls ? " pannable" : ""}${panning ? " panning" : ""}`}
        onPointerDown={startPan} onPointerMove={movePan} onPointerUp={endPan} onPointerCancel={endPan} onLostPointerCapture={endPan}
        onClick={() => {
          if (panned.current) panned.current = false;
          else onSelect({ kind: "desktop" });
        }}>
      {!placed.length && <p className="ws-muted">{gnomeExtensionOff(status) ? "Turn on Nimble’s GNOME extension to see your displays." : "No connected displays were reported."}</p>}
      <div className="map-stage" data-scale={Math.round(scale * 100)}>
        <div className="map-canvas" style={{ width: canvasWidth, height: canvasHeight }}>
          {placed.map(({ display, rect, portrait, bar, labels, stand }) => {
            const shelf = owners.filter(({ id }) => id.display?.id === display.id);
            const active = shelf.find(({ id }) => id.state?.focused) ?? shelf.find(({ id }) => id.state?.active);
            const chosen = selection.kind === "workspace" ? shelf.find(({ row }) => row.name === selection.workspace) : undefined;
            const showing = chosen ?? active;
            const apps = live ? showing?.id.state?.apps ?? (showing ? [] : undefined) : undefined;
            const { gap } = displayLayout(tiling, display, known);
            const { layout: defaultLayout, zones: layoutZones } = resolveZones({ workspace: showing?.row.name ?? null, display: display.id }, tiling, rows, known);
            const layout = (live ? showing?.id.state?.activeLayout : undefined) ?? defaultLayout;
            const barHeight = showsBar ? Math.max(14, Math.round(rect.height * 0.07)) : 0;
            const area = { x: 0, y: 0, width: rect.width - 8, height: rect.height - 8 - barHeight };
            const zones = layout === "zones" ? mapZones(layoutZones, display, tiling, known, area) : [];
            const count = Math.min(MAX_DRAWN, apps?.length ?? (portrait || display.builtIn ? 2 : 3));
            const occupants = live ? showing?.id.state?.zoneWindows : undefined;
            const groups = zones.map((zone, index) => (occupants
              ? occupants.filter(({ zone: id }) => id === zone.id).map(({ app }) => app)
              : Array.from({ length: index === 0 ? Number(count > 0) + Math.max(0, count - zones.length) : Number(count > index) },
                (_, slot) => apps?.[slot === 0 ? index : zones.length + slot - 1] ?? "")));
            const windows = layout === "zones"
              ? zones.flatMap(({ frame }, index) => groups[index].length ? [{
                frame: { x: frame.x + 2, y: frame.y + 2, width: Math.max(0, frame.width - 4), height: Math.max(0, frame.height - 4) },
                app: groups[index][0], extra: groups[index].length - 1,
                focus: occupants ? occupants[0]?.zone === zones[index].id : index === 0,
              }] : [])
              : sampleWindows(area, layout, Math.max(5, gap * 0.5 * scale), portrait || !!display.builtIn, apps?.length).map((frame, index, list) => ({
                frame, app: apps?.[index] || (apps ? "Window" : ""), extra: index === list.length - 1 ? (apps?.length ?? list.length) - list.length : 0, focus: index === 0,
              }));
            const focused = display === focusDisplay?.display && (!chosen || chosen === active);
            return (
              <div key={display.id} className={`map-display${portrait ? " portrait" : ""}${labels === "above" ? " labels-above" : ""}`}
                style={{ left: rect.x, top: labels === "above" ? rect.y + rect.height : rect.y, width: rect.width, "--map-label-width": `${LABEL_WIDTH}px` } as CSSProperties}>
                <div className="map-frame" style={{ width: rect.width, height: rect.height }}>
                {part(`${display.name}${display.primary ? ", main display" : ""}`, { kind: "display", display: display.id }, "map-bezel",
                  { width: rect.width, height: rect.height })}
                <div className="map-screen" style={{ width: rect.width - 8, height: rect.height - 8 }}>
                  {showsBar && (barOn ? (
                    <div className={`map-bar ${bar}`} style={{ height: barHeight }}>
                      {part(`Workspace bar on ${display.name}`, { kind: "bar", display: display.id }, "map-bar-body")}
                      {shelf.length > 0 && part(`Workspace numbers on ${display.name}`, { kind: "barPart", part: "numbers", display: display.id }, "map-numbers", undefined,
                        shelf.slice(0, 9).map(({ row, index, id }) => (
                          <i key={row.name} className={id.state?.focused || id.state?.active ? "on" : undefined}>{index + 1}</i>
                        )))}
                      {bar !== "numbers" && (bar === "compact" ? READINGS.filter((id) => id === "frontApp" || id === "clock") : READINGS).map((id) => {
                        const hidden = hiddenReadings[display.id]?.includes(id);
                        return part(`${BAR_PART_NAMES[id]} on ${display.name}${hidden ? ", hidden" : ""}`, { kind: "barPart", part: id, display: display.id },
                          `map-reading r-${id}${hidden ? " off" : ""}`, undefined, readingText(id, now));
                      })}
                    </div>
                  ) : part(`Workspace bar is off on ${display.name}. Select to turn it on.`, { kind: "bar", display: display.id }, "map-bar-off",
                    { height: barHeight }, bar === "full" ? "Workspace bar is off" : null))}
                  <div className="map-windows" style={{ height: area.height }}>
                    {part(`Layout on ${display.name}`, { kind: "layout", display: display.id }, "map-space")}
                    {zones.map(({ id, frame }, index) => <span key={id} className={`map-zone${groups[index].length ? "" : " empty"}`}
                      role="img" aria-label={`Zone ${index + 1}${groups[index].length ? "" : ", empty"}`}
                      style={{ left: frame.x, top: frame.y, width: frame.width, height: frame.height }}>{groups[index].length ? "" : index + 1}</span>)}
                    {layout !== "zones" && apps && !apps.length && <span className="map-empty">{showing ? `No windows on ${showing.row.name}` : "No windows"}</span>}
                    {windows.map(({ frame, app, extra, focus }, index) => {
                      const highlight = focused && focus;
                      const style = { left: frame.x, top: frame.y, width: frame.width, height: frame.height };
                      const title = app ? <span className="map-window-app">{app}{extra > 0 ? ` +${extra}` : ""}</span> : undefined;
                      return highlight
                        ? part("Focus highlight", { kind: "focus" }, `map-window focus${paused ? " paused" : ""}`, style, title)
                        : <span key={index} className="map-window-wrap">{part(app ? `${app} window on ${display.name}` : `Sample window on ${display.name}`, { kind: "layout", display: display.id }, "map-window", style, title)}</span>;
                    })}
                  </div>
                </div>
                </div>
                {stand && (display.builtIn ? <span className="map-base" style={{ width: rect.width + 24 }} aria-hidden="true" />
                  : <span className="map-stand" aria-hidden="true"><i /><b /></span>)}
                <div className="map-name"><strong>{display.name}</strong>{display.primary && <span className="map-tag">Main</span>}{display.builtIn && <span className="map-tag">Built-in</span>}
                  <small>{display.workArea.width} × {display.workArea.height}</small>
                  {chosen && <span className="map-tag">{chosen.row.name}’s layout</span>}</div>
                <ul className={`map-shelf${over === display.id ? " drop" : ""}`} aria-label={`Workspaces on ${display.name}`}
                  onDragOver={(event) => { if (dragging.current && onMove) { event.preventDefault(); setOver(display.id); } }}
                  onDragLeave={() => setOver(null)}
                  onDrop={(event) => {
                    event.preventDefault();
                    const name = dragging.current;
                    dragging.current = null;
                    setOver(null);
                    if (name && onMove && !shelf.some(({ row }) => row.name === name)) onMove(name, display.id);
                  }}>
                  {shelf.map(({ row, index }) => {
                    const number = index + 1;
                    const name = row.name === String(number) ? "" : row.name;
                    const label = name ? `${name}, Workspace ${number}` : `Workspace ${number}`;
                    return (
                      <li key={row.name} draggable={!!onMove}
                        onDragStart={(event) => { dragging.current = row.name; event.dataTransfer.effectAllowed = "move"; event.dataTransfer.setData("text/plain", row.name); }}
                        onDragEnd={() => { dragging.current = null; setOver(null); }}>
                        {part(label, { kind: "workspace", workspace: row.name, index }, "map-chip", undefined,
                          <><span className="ws-plate small" style={plateStyle(row.color, index)}>{number}</span>{name}</>)}
                      </li>
                    );
                  })}
                  {onCreate && <li><button type="button" className="map-part map-chip map-add" aria-label={`New Workspace on ${display.name}`} title={`New Workspace on ${display.name}`}
                    onClick={(event) => { event.stopPropagation(); onCreate({ display: display.id }); }}>+</button></li>}
                </ul>
              </div>
            );
          })}
        </div>
      </div>
      {hint && <p className="map-hint">Drag a Workspace to another display’s Workspaces to move it there.</p>}
      </div>
      <MapActions selection={selection} display={"display" in selection ? status.displays.find((screen) => screen.id === selection.display) : undefined}
        macos={showsBar} barOn={barOn} onSelect={onAction} onCreate={onCreate} />
    </section>
  );
}
