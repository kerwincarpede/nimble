import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import type { Action } from "../runtime/types";
import type { RelativeRect } from "./api";
import { dropPosition } from "./benchMapGeometry";
import { moveItem } from "./profile";

const START_DISTANCE = 5;
const LIST_MARGIN = 24;
const SCROLL_EDGE = 56;
const SCROLL_STEP = 14;

export interface DragSource {
  itemId: string;
  placementId?: string;
  label: string;
  from: "list" | "map";
  reorders: boolean;
  places: boolean;
}

export interface DropTarget {
  displayId: string;
  rect: RelativeRect;
  name: string;
}

export interface BenchDrag {
  source: DragSource;
  x: number;
  y: number;
  target: DropTarget | null;
  order: Action[] | null;
}

interface Options {
  items: Action[];
  onReorder: (items: Action[]) => void;
  onPlace: (source: DragSource, target: DropTarget) => void;
}

function inside(box: DOMRect, x: number, y: number, margin = 0) {
  return x >= box.left - margin && x <= box.right + margin && y >= box.top - margin && y <= box.bottom + margin;
}

function targetAt(area: HTMLElement, x: number, y: number): DropTarget | null {
  const view = area.getBoundingClientRect();
  if (view.height && !inside(view, x, y)) return null;
  for (const screen of area.querySelectorAll<HTMLElement>("[data-drop-display]")) {
    const box = screen.getBoundingClientRect();
    if (box.width && box.height && inside(box, x, y)) {
      return { displayId: screen.dataset.dropDisplay!, ...dropPosition((x - box.left) / box.width, (y - box.top) / box.height) };
    }
  }
  return null;
}

function orderAt(area: HTMLElement, order: Action[], id: string, x: number, y: number): Action[] | null {
  const rows = [...area.querySelectorAll<HTMLElement>(".bench-items > [data-k]")];
  const boxes = rows.map((row) => row.getBoundingClientRect());
  const first = boxes[0];
  const last = boxes[boxes.length - 1];
  if (!first || !inside(new DOMRect(first.left, first.top, first.width, last.bottom - first.top), x, y, LIST_MARGIN)) return null;
  const from = order.findIndex((item) => item.id === id);
  let to = boxes.findIndex((box) => y < box.top + box.height / 2);
  if (to < 0) to = boxes.length - 1;
  else if (to > from) to -= 1;
  return moveItem(order, from, to);
}

export function useBenchDrag(options: Options) {
  const [drag, setDrag] = useState<BenchDrag | null>(null);
  const latest = useRef(options);
  const stop = useRef<(() => void) | null>(null);
  useEffect(() => {
    latest.current = options;
  });
  useEffect(() => () => stop.current?.(), []);

  const start = (event: ReactPointerEvent<HTMLElement>, source: DragSource) => {
    const area = event.currentTarget.closest<HTMLElement>(".wi-scroll");
    if (event.button !== 0 || event.isPrimary === false || !area || (!source.reorders && !source.places)) return;
    stop.current?.();
    const pointer = event.pointerId;
    const origin = { x: event.clientX, y: event.clientY };
    let current: BenchDrag | null = null;
    let frame = 0;

    const update = (x: number, y: number) => {
      const target = source.places ? targetAt(area, x, y) : null;
      const items = latest.current.items;
      const order = !target && source.reorders ? orderAt(area, current?.order ?? items, source.itemId, x, y) : null;
      current = { source, x, y, target, order };
      setDrag(current);
    };
    const scroll = () => {
      frame = requestAnimationFrame(scroll);
      if (!current) return;
      const box = area.getBoundingClientRect();
      const step = current.y < box.top + SCROLL_EDGE ? -SCROLL_STEP : current.y > box.bottom - SCROLL_EDGE ? SCROLL_STEP : 0;
      const before = area.scrollTop;
      if (step) area.scrollTop += step;
      if (area.scrollTop !== before) update(current.x, current.y);
    };
    const end = () => {
      cancelAnimationFrame(frame);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", drop);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("blur", end);
      window.removeEventListener("keydown", escape, true);
      stop.current = null;
      current = null;
      setDrag(null);
    };
    const move = (next: PointerEvent) => {
      if (next.pointerId !== pointer) return;
      if (!current) {
        if (Math.hypot(next.clientX - origin.x, next.clientY - origin.y) < START_DISTANCE) return;
        frame = requestAnimationFrame(scroll);
      }
      update(next.clientX, next.clientY);
    };
    const ignoreClick = () => {
      const ignore = (click: MouseEvent) => {
        click.preventDefault();
        click.stopPropagation();
      };
      window.addEventListener("click", ignore, { capture: true, once: true });
      setTimeout(() => window.removeEventListener("click", ignore, true));
    };
    const drop = (next: PointerEvent) => {
      if (next.pointerId !== pointer) return;
      const dropped = current;
      end();
      if (!dropped) return;
      ignoreClick();
      const { items, onReorder, onPlace } = latest.current;
      if (dropped.target) onPlace(source, dropped.target);
      else if (dropped.order && dropped.order.some((item, index) => item.id !== items[index]?.id)) onReorder(dropped.order);
    };
    const cancel = (next: PointerEvent) => {
      if (next.pointerId === pointer) end();
    };
    const escape = (key: KeyboardEvent) => {
      if (key.key !== "Escape" || !current) return;
      key.preventDefault();
      key.stopPropagation();
      end();
      window.addEventListener("pointerup", ignoreClick, { once: true, capture: true });
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", drop);
    window.addEventListener("pointercancel", cancel);
    window.addEventListener("blur", end);
    window.addEventListener("keydown", escape, true);
    stop.current = end;
  };

  return { drag, start };
}
