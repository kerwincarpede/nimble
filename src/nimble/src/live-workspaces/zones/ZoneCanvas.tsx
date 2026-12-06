import { useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import type { Rect } from "../map/layout";
import {
  dividerLabel, dividers, moveDivider, proportion, snapDivider, stepDivider, zoneToward,
  type Arrow, type Axis, type Divider, type SnapEdge,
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

const ARROWS: string[] = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"];

export default function ZoneCanvas({ zones, geometry, selected, onSelect, onEdit, onSplit, onKeyEdit, snapEdges = [], onSnap, overlay = false }: {
  zones: Zone[];
  geometry: ZoneGeometry;
  selected: string[];
  onSelect: (id: string, add: boolean) => void;
  onEdit: (zones: Zone[]) => void;
  onSplit: (zone: Zone, axis: Axis, fraction: number) => void;
  onKeyEdit: (key: string, id: string) => boolean;
  snapEdges?: SnapEdge[];
  onSnap?: (label: string) => void;
  overlay?: boolean;
}) {
  const canvas = useRef<HTMLDivElement>(null);
  const drag = useRef<Drag | null>(null);
  const [preview, setPreview] = useState<{ zones: Zone[]; lineId: string } | null>(null);
  const { screen, available, area } = geometry;
  const bar = Math.max(0, available.y - screen.y);
  const displayed = preview?.zones ?? zones;
  const span = (axis: Axis) => axis === "x" ? area.width : area.height;
  const focusZone = (id: string) => Array.from(canvas.current?.querySelectorAll<HTMLButtonElement>("[data-zone]") ?? [])
    .find((button) => button.dataset.zone === id)?.focus();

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
    if (!current || event.pointerId !== current.pointer) return;
    const pointer = current.line.axis === "x" ? event.clientX : event.clientY;
    const position = proportion(pointer - current.origin, current.length);
    const snap = snapDivider(current.line, position, current.span, snapEdges, event.altKey);
    current.at = snap.at;
    setPreview({ zones: moveDivider(current.zones, current.line, snap.at), lineId: current.line.id });
    onSnap?.(snap.label ?? "");
  };
  const finishDrag = (event: PointerEvent, save: boolean) => {
    const current = drag.current;
    if (!current || current.pointer !== event.pointerId) return;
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
    } else if (onKeyEdit(event.key.toLowerCase(), zone.id)) event.preventDefault();
  };

  const screenContents = <div ref={canvas} className={`zone-canvas${overlay ? " overlay" : ""}`} style={{ aspectRatio: `${screen.width} / ${screen.height}` }}
    onPointerMove={moveDrag} onPointerUp={(event) => finishDrag(event, true)} onPointerCancel={(event) => finishDrag(event, false)}
    onLostPointerCapture={(event) => finishDrag(event, false)}>
    {!overlay && bar > 0 && <div className="zone-bar" style={positionStyle({ ...screen, height: bar }, screen)}>Workspace bar</div>}
    {displayed.map((zone, index) => {
      const frame = zoneFrame(zone, geometry);
      return <button className="zone-region" key={zone.id} type="button" data-zone={zone.id} style={positionStyle(frame, screen)}
        aria-label={`Zone ${index + 1}, ${frame.width} by ${frame.height} points`}
        aria-pressed={selected.includes(zone.id)} onClick={(event) => {
          if (event.detail < 2) onSelect(zone.id, event.shiftKey);
        }}
        onDoubleClick={(event) => {
          const box = event.currentTarget.getBoundingClientRect();
          const axis = frame.width >= frame.height ? "x" : "y";
          const raw = axis === "x" ? (event.clientX - box.left) / box.width : (event.clientY - box.top) / box.height;
          const fraction = Math.abs(raw - 0.5) < 0.04 || !Number.isFinite(raw) ? 0.5 : Math.max(0.15, Math.min(0.85, raw));
          onSplit(zone, axis, fraction);
        }} onKeyDown={(event) => keyZone(event, zone)}>
        <strong>{index + 1}</strong><span className={Math.min(frame.width, frame.height) < WARN_SIZE ? "small-zone" : ""}>{frame.width} × {frame.height} pt</span>
      </button>;
    })}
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
