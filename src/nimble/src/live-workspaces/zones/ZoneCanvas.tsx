import { useEffect, useEffectEvent, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { shortcutKey } from "../../leader/menuKeys";
import type { Rect } from "../map/layout";
import {
  dividerLabel, dividers, mergeBounds, moveDivider, proportion, sliceAt, sliceAxis, snapDivider, splitZone, stepDivider, zoneAt, zonesWithin, zoneToward,
  type Arrow, type Axis, type Divider, type Point, type Slice, type SnapEdge,
} from "./edits";
import { positionStyle, project, zoneFrame, WARN_SIZE, type ZoneGeometry } from "./geometry";
import type { Zone } from "./presets";

interface Drag {
  line: Divider;
  pointer: number;
  origin: number;
  length: number;
  span: number;
  zones: Zone[];
  at: number;
}

interface Press {
  pointer: number;
  zone: Zone;
  clientX: number;
  clientY: number;
  from: Point | null;
}

const ARROWS: string[] = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"];
const DRAG_START = 5;

export default function ZoneCanvas({ zones, geometry, selected, onSelect, onSelectMany, onEdit, onSplit, onMerge, onKeyEdit, snapEdges = [], onSnap, overlay = false }: {
  zones: Zone[];
  geometry: ZoneGeometry;
  selected: string[];
  onSelect: (id: string, add: boolean) => void;
  onSelectMany: (ids: string[]) => void;
  onEdit: (zones: Zone[]) => void;
  onSplit: (zone: Zone, axis: Axis, fraction: number) => void;
  onMerge: (ids: string[]) => void;
  onKeyEdit: (key: string, id: string) => boolean;
  snapEdges?: SnapEdge[];
  onSnap?: (label: string) => void;
  overlay?: boolean;
}) {
  const canvas = useRef<HTMLDivElement>(null);
  const drag = useRef<Drag | null>(null);
  const press = useRef<Press | null>(null);
  const [preview, setPreview] = useState<{ zones: Zone[]; lineId: string } | null>(null);
  const [hover, setHover] = useState<{ zone: string; point: Point | null; freely: boolean } | null>(null);
  const [flip, setFlip] = useState(false);
  const [box, setBox] = useState<{ from: Point; to: Point } | null>(null);
  const { screen, available, area } = geometry;
  const bar = Math.max(0, available.y - screen.y);
  const displayed = preview?.zones ?? zones;
  const span = (axis: Axis) => axis === "x" ? area.width : area.height;
  const focusZone = (id: string) => Array.from(canvas.current?.querySelectorAll<HTMLButtonElement>(".zone-badge[data-zone]") ?? [])
    .find((button) => button.dataset.zone === id)?.focus();
  const focusKept = useEffectEvent(() => {
    if (document.activeElement === document.body) focusZone(selected[0] ?? zones[0]?.id);
  });
  const zoneIds = zones.map(({ id }) => id).join(" ");
  const shownIds = useRef(zoneIds);
  useEffect(() => {
    if (shownIds.current === zoneIds) return;
    shownIds.current = zoneIds;
    focusKept();
  }, [zoneIds]);
  useEffect(() => {
    const track = (event: globalThis.KeyboardEvent) => { if (event.key === "Shift") setFlip(event.type === "keydown"); };
    window.addEventListener("keydown", track);
    window.addEventListener("keyup", track);
    return () => {
      window.removeEventListener("keydown", track);
      window.removeEventListener("keyup", track);
    };
  }, []);
  const toLayout = (clientX: number, clientY: number): Point | null => {
    const bounds = canvas.current?.getBoundingClientRect();
    if (!bounds?.width || !bounds.height) return null;
    const x = screen.x + (clientX - bounds.left) * screen.width / bounds.width;
    const y = screen.y + (clientY - bounds.top) * screen.height / bounds.height;
    return { x: proportion(x - area.x, area.width), y: proportion(y - area.y, area.height) };
  };
  const sliceFor = (zone: Zone, point: Point | null, freely: boolean): Slice | null => {
    const axis = sliceAxis(zone, geometry, flip);
    return sliceAt(zones, zone, axis, point ? point[axis] : null, freely);
  };
  const hoveredZone = hover && !box && !preview ? zones.find(({ id }) => id === hover.zone) : undefined;
  const slice = hoveredZone && hover ? sliceFor(hoveredZone, hover.point, hover.freely) : null;
  const marked = box ? zonesWithin(zones, box.from, box.to) : [];

  const pressZone = (event: PointerEvent) => {
    if (event.button !== 0 || drag.current || !canvas.current) return;
    if ((event.target as Element).closest(".zone-divider, .zone-badge, .zone-merge")) return;
    const from = toLayout(event.clientX, event.clientY);
    const id = (event.target as Element).closest<HTMLElement>("[data-zone]")?.dataset.zone;
    const zone = (from && zoneAt(zones, from)) ?? zones.find((item) => item.id === id);
    if (!zone) return;
    press.current = { pointer: event.pointerId, zone, clientX: event.clientX, clientY: event.clientY, from };
    canvas.current.setPointerCapture?.(event.pointerId);
  };
  const hoverZone = (event: PointerEvent) => {
    const current = press.current;
    if (current && event.pointerId === current.pointer) {
      const moved = Math.hypot(event.clientX - current.clientX, event.clientY - current.clientY) > DRAG_START;
      const to = toLayout(event.clientX, event.clientY);
      if ((moved || box) && current.from && to) setBox({ from: current.from, to });
      return;
    }
    const point = toLayout(event.clientX, event.clientY);
    const id = (event.target as Element).closest<HTMLElement>(".zone-region[data-zone]")?.dataset.zone;
    if (!id || (event.target as Element).closest(".zone-badge, .zone-merge")) {
      if (hover) setHover(null);
      return;
    }
    setHover({ zone: (point && zoneAt(zones, point)?.id) || id, point, freely: event.altKey });
    if (event.shiftKey !== flip) setFlip(event.shiftKey);
  };
  const releaseZone = (event: PointerEvent, save: boolean) => {
    const current = press.current;
    if (!current || current.pointer !== event.pointerId) return;
    press.current = null;
    const chosen = box ? zonesWithin(zones, box.from, box.to) : null;
    setBox(null);
    if (!save) return;
    if (chosen) {
      if (chosen.length) onSelectMany(chosen);
      return;
    }
    const cut = sliceFor(current.zone, toLayout(event.clientX, event.clientY) ?? current.from, event.altKey);
    if (cut) onSplit(current.zone, cut.axis, cut.fraction);
    else onSplit(current.zone, sliceAxis(current.zone, geometry, flip), 0.5);
  };

  const startDrag = (event: PointerEvent, line: Divider) => {
    if (event.button !== 0 || !canvas.current || drag.current) return;
    const bounds = canvas.current.getBoundingClientRect();
    const axis = line.axis;
    const screenLength = axis === "x" ? screen.width : screen.height;
    const pixelLength = axis === "x" ? bounds.width : bounds.height;
    if (!screenLength || !pixelLength || !span(axis)) return;
    const scale = pixelLength / screenLength;
    const length = span(axis) * scale;
    const canvasOrigin = axis === "x" ? bounds.left : bounds.top;
    const origin = canvasOrigin + (area[axis] - screen[axis]) * scale;
    drag.current = { line, pointer: event.pointerId, origin, length, span: span(axis), zones, at: line.at };
    canvas.current.setPointerCapture?.(event.pointerId);
    setPreview({ zones, lineId: line.id });
  };
  const moveDrag = (event: PointerEvent) => {
    const current = drag.current;
    if (!current || event.pointerId !== current.pointer) {
      hoverZone(event);
      return;
    }
    const pointer = current.line.axis === "x" ? event.clientX : event.clientY;
    const position = proportion(pointer - current.origin, current.length);
    const snap = snapDivider(current.line, position, current.span, snapEdges, event.altKey);
    current.at = snap.at;
    setPreview({ zones: moveDivider(current.zones, current.line, snap.at), lineId: current.line.id });
    onSnap?.(snap.label ?? "");
  };
  const finishDrag = (event: PointerEvent, save: boolean) => {
    const current = drag.current;
    if (!current || current.pointer !== event.pointerId) {
      releaseZone(event, save);
      return;
    }
    drag.current = null;
    setPreview(null);
    if (save && current.at !== current.line.at) onEdit(moveDivider(current.zones, current.line, current.at));
    if (!save) onSnap?.("");
  };
  const keyZone = (event: KeyboardEvent, zone: Zone) => {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    if (ARROWS.includes(event.key)) {
      event.preventDefault();
      const next = zoneToward(zones, zone.id, event.key as Arrow);
      if (next) {
        focusZone(next.id);
        onSelect(next.id, event.shiftKey);
      }
    } else if (onKeyEdit(shortcutKey(event), zone.id)) event.preventDefault();
  };

  const screenContents = <div ref={canvas} className={`zone-canvas${overlay ? " overlay" : ""}`} style={{ aspectRatio: `${screen.width} / ${screen.height}` }}
    onPointerDown={pressZone} onPointerMove={moveDrag} onPointerUp={(event) => finishDrag(event, true)} onPointerCancel={(event) => finishDrag(event, false)}
    onPointerLeave={() => setHover(null)} onLostPointerCapture={(event) => finishDrag(event, false)}>
    {!overlay && bar > 0 && <div className="zone-bar" style={positionStyle({ ...screen, height: bar }, screen)}>Workspace bar</div>}
    {displayed.map((zone, index) => {
      const frame = zoneFrame(zone, geometry);
      const pressed = selected.includes(zone.id);
      return <div key={zone.id} data-zone={zone.id} style={positionStyle(frame, screen)}
        className={`zone-region${pressed ? " selected" : ""}${marked.includes(zone.id) ? " marked" : ""}`}>
        <button className="zone-badge" type="button" data-zone={zone.id} aria-label={`Zone ${index + 1}, ${frame.width} by ${frame.height} points`}
          aria-pressed={pressed} onClick={(event) => {
            event.currentTarget.focus();
            onSelect(zone.id, event.shiftKey);
          }} onKeyDown={(event) => keyZone(event, zone)}>
          <strong>{index + 1}</strong><span className={Math.min(frame.width, frame.height) < WARN_SIZE ? "small-zone" : ""}>{frame.width} × {frame.height} pt</span>
        </button>
      </div>;
    })}
    {slice && <SliceLine slice={slice} zones={zones} geometry={geometry} />}
    {box && <div className="zone-box" aria-hidden="true" style={positionStyle(layoutRect(box.from, box.to, geometry), screen)} />}
    {!box && selected.length > 1 && <MergeButton zones={zones} selected={selected} geometry={geometry} onMerge={onMerge} />}
    {dividers(displayed).map((line) => {
      const horizontal = line.axis === "x";
      const at = project(line.at, span(line.axis));
      const across = span(horizontal ? "y" : "x");
      const from = project(line.from, across);
      const length = project(line.to, across) - from;
      const frame: Rect = horizontal
        ? { x: area.x + at, y: area.y + from, width: 0, height: length }
        : { x: area.x + from, y: area.y + at, width: length, height: 0 };
      const ids = (ids: string[]) => displayed.flatMap((zone, index) => ids.includes(zone.id) ? [index + 1] : []).join(" and ");
      const label = dividerLabel(line.at);
      return <div key={line.id} className={`zone-divider ${horizontal ? "vertical" : "horizontal"}${preview?.lineId === line.id ? " dragging" : ""}`}
        role="slider" tabIndex={0} style={{ ...positionStyle(frame, screen), ...(horizontal ? { width: undefined } : { height: undefined }) }} aria-orientation={horizontal ? "horizontal" : "vertical"}
        aria-label={`Line between zones ${ids(line.before)} and ${ids(line.after)}`}
        aria-valuemin={project(line.min, span(line.axis))} aria-valuemax={project(line.max, span(line.axis))}
        aria-valuenow={at} aria-valuetext={`${at} points, ${label}`}
        onPointerDown={(event) => startDrag(event, line)} onKeyDown={(event) => {
          const backward = horizontal ? "ArrowLeft" : "ArrowUp";
          const forward = horizontal ? "ArrowRight" : "ArrowDown";
          if (event.key !== backward && event.key !== forward) return;
          event.preventDefault();
          const next = stepDivider(line, span(line.axis), event.key === backward ? -1 : 1, event.shiftKey, event.altKey);
          if (next !== line.at) onEdit(moveDivider(zones, line, next));
        }}>
        <span className="zone-grab" /><span className="zone-divider-label">{label}{overlay && ` · ${at} pt`}</span>
      </div>;
    })}
  </div>;

  if (overlay) return screenContents;
  return <div className="zone-bezel" style={{ width: `min(100%, ${Math.min(900, screen.width * 470 / Math.max(1, screen.height))}px)` }}>
    {screenContents}
  </div>;
}

function layoutRect(from: Point, to: Point, { area }: ZoneGeometry): Rect {
  const left = project(Math.min(from.x, to.x), area.width);
  const top = project(Math.min(from.y, to.y), area.height);
  return {
    x: area.x + left, y: area.y + top,
    width: project(Math.max(from.x, to.x), area.width) - left, height: project(Math.max(from.y, to.y), area.height) - top,
  };
}

function SliceLine({ slice, zones, geometry }: { slice: Slice; zones: Zone[]; geometry: ZoneGeometry }) {
  const { zone, axis, at, fraction } = slice;
  const { area, screen } = geometry;
  const frame = zoneFrame(zone, geometry);
  const parts = splitZone(zones, zone, axis, fraction, "slice").filter(({ id }) => id === zone.id || id === "slice")
    .map((part) => zoneFrame(part, geometry)[axis === "x" ? "width" : "height"]);
  const line: Rect = axis === "x"
    ? { x: area.x + project(at, area.width), y: frame.y, width: 0, height: frame.height }
    : { x: frame.x, y: area.y + project(at, area.height), width: frame.width, height: 0 };
  return <div className={`zone-slice ${axis === "x" ? "vertical" : "horizontal"}`} aria-hidden="true" style={positionStyle(line, screen)}>
    <span>{parts.join(axis === "x" ? " | " : " / ")} pt</span>
  </div>;
}

function MergeButton({ zones, selected, geometry, onMerge }: { zones: Zone[]; selected: string[]; geometry: ZoneGeometry; onMerge: (ids: string[]) => void }) {
  const bounds = mergeBounds(zones, selected);
  if (!bounds) return null;
  const frame = zoneFrame({ ...bounds, id: "merge" }, geometry);
  const { left, top } = positionStyle({ x: frame.x + frame.width / 2, y: frame.y + frame.height / 2, width: 0, height: 0 }, geometry.screen);
  return <button type="button" className="btn ink zone-merge" style={{ left, top }}
    onClick={() => onMerge(selected)}>Merge {selected.length} zones</button>;
}
