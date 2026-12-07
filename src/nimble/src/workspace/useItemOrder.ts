import { useRef, useState, type PointerEvent } from "react";
import { useFlip } from "../app/motion";
import type { Action } from "../runtime/types";
import { moveItem } from "./profile";
import { dropIndex, settledRows } from "./rowPositions";

export function useItemOrder<List extends HTMLUListElement | HTMLOListElement>(items: Action[], onChange: (items: Action[]) => void) {
  const list = useRef<List>(null);
  const [drag, setDrag] = useState<{ id: string; order: Action[] } | null>(null);
  const [announce, setAnnounce] = useState("");
  const shown = drag?.order ?? items;
  useFlip(list, shown.map((item) => item.id).join());

  const announceMove = (item: Action, index: number) => setAnnounce(`${item.label} moved to position ${index + 1} of ${items.length}.`);
  const move = (from: number, to: number) => {
    const next = moveItem(items, from, to);
    if (next === items) return;
    onChange(next);
    announceMove(items[from], to);
  };

  const startDrag = (event: PointerEvent<HTMLButtonElement>, id: string) => {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture?.(event.pointerId);
    setDrag({ id, order: items });
  };
  const moveDrag = (event: PointerEvent<HTMLButtonElement>) => {
    if (!drag || !list.current) return;
    const from = drag.order.findIndex((item) => item.id === drag.id);
    const to = dropIndex(settledRows(list.current), from, event.clientY);
    if (to !== from) setDrag({ id: drag.id, order: moveItem(drag.order, from, to) });
  };
  const endDrag = () => {
    if (!drag) return;
    const from = items.findIndex(({ id }) => id === drag.id);
    const to = drag.order.findIndex(({ id }) => id === drag.id);
    move(from, to);
    setDrag(null);
  };
  const cancelDrag = () => setDrag(null);

  return { list, shown, dragging: drag?.id, announce, move, startDrag, moveDrag, endDrag, cancelDrag };
}
