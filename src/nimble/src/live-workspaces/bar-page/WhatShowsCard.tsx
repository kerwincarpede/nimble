import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent } from "react";
import Dialog from "../../app/Dialog";
import { Switch } from "../../app/controls";
import { Grip, Icon } from "../../app/icons";
import { useFlip } from "../../app/motion";
import { AiUsageChoices } from "../../bar/AiUsageAccounts";
import type { CapsuleId, CapsuleZone } from "../../bar/api";
import { settledRows } from "../../workspace/rowPositions";
import { Card } from "../PageParts";
import { columnsOf, moved, neighbour, ordinal, sameOrder, zonesOf, type Column, type Placed, type ZonedDisplay } from "./arrangement";
import { CAPSULE_ICON, CAPSULE_NAME, listed } from "./words";

export const WHAT_SHOWS_HELP = "Drag a handle to move a capsule up, down or to another side, or click it to choose where.";
const name = (id: CapsuleId) => CAPSULE_NAME[id];
const DRAG_START = 4;
const ROOM_FOR_CONFIGURE = 300;

interface Press {
  id: CapsuleId;
  pointer: number;
  x: number;
  y: number;
  grab: { x: number; y: number; width: number };
}

interface Drag {
  id: CapsuleId;
  pointer: number;
  over: CapsuleZone;
  index: number;
  allowed: boolean;
  line: number | null;
  ghost: { left: number; top: number; width: number };
}

function ZoneGlyph({ column, count }: { column: Column; count: number }) {
  const at = column.axis === "tab" ? 1 : ["start", "centre", "end"].indexOf(column.zone);
  return (
    <span className={`bp-zone-glyph ${column.axis}`} aria-hidden="true">
      {Array.from({ length: count }, (_, index) => <i key={index} className={index === at ? "on" : undefined} />)}
    </span>
  );
}

function MoveMenu({ label, items, onClose }: {
  label: string;
  items: { label: string; key: string; disabled?: boolean; run: () => void }[];
  onClose: (refocus: boolean) => void;
}) {
  const popup = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  useEffect(() => { close.current = onClose; });
  useEffect(() => {
    popup.current?.querySelector<HTMLButtonElement>('[role="menuitem"]:enabled')?.focus({ preventScroll: true });
    const outside = (event: globalThis.PointerEvent) => {
      if (event.target instanceof Node && !popup.current?.parentElement?.contains(event.target)) close.current(false);
    };
    document.addEventListener("pointerdown", outside);
    return () => document.removeEventListener("pointerdown", outside);
  }, []);
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    event.stopPropagation();
    if (event.key === "Escape" || event.key === "Tab") {
      if (event.key === "Escape") event.preventDefault();
      onClose(event.key === "Escape");
      return;
    }
    if (!["ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    const choices = [...(popup.current?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]:enabled') ?? [])];
    if (!choices.length) return;
    const index = choices.indexOf(document.activeElement as HTMLButtonElement);
    const next = event.key === "Home" ? 0 : event.key === "End" ? choices.length - 1
      : event.key === "ArrowUp" ? (index <= 0 ? choices.length - 1 : index - 1) : (index + 1) % choices.length;
    choices[next].focus();
  };
  return (
    <div ref={popup} className="pop bp-move-menu" role="menu" aria-label={label} tabIndex={-1} onKeyDown={onKeyDown}>
      {items.map((item) => <button key={item.label} type="button" role="menuitem" tabIndex={-1} disabled={item.disabled}
        onClick={() => { onClose(true); item.run(); }}>
        {item.label}<small aria-hidden="true">{item.key}</small>
      </button>)}
    </div>
  );
}

export default function WhatShowsCard({ display, capsules, presetName, onChange, onArrange, onReset }: {
  display: ZonedDisplay;
  capsules: CapsuleId[];
  presetName: string;
  onChange: (id: CapsuleId, enabled: boolean) => void;
  onArrange: (list: Placed[]) => void;
  onReset: () => void;
}) {
  const id = useId();
  const board = useRef<HTMLDivElement>(null);
  const lists = useRef(new Map<CapsuleZone, HTMLUListElement>());
  const grips = useRef(new Map<CapsuleId, HTMLButtonElement>());
  const refocus = useRef<CapsuleId | null>(null);
  const press = useRef<Press | null>(null);
  const dragged = useRef(false);
  const active = useRef<Drag | null>(null);
  const [drag, showDrag] = useState<Drag | null>(null);
  const [menu, setMenu] = useState<CapsuleId | null>(null);
  const [configuring, setConfiguring] = useState(false);
  const [aiRoom, setAiRoom] = useState(0);
  const aiRow = useRef<ResizeObserver | null>(null);
  const watchAi = useCallback((element: HTMLLIElement | null) => {
    aiRow.current?.disconnect();
    aiRow.current = null;
    if (!element || typeof ResizeObserver !== "function") return;
    aiRow.current = new ResizeObserver(() => setAiRoom(element.clientWidth));
    aiRow.current.observe(element);
  }, []);
  const roomy = aiRoom === 0 || aiRoom >= ROOM_FOR_CONFIGURE;
  const configure = (labelled: boolean) => <button type="button" className={labelled ? "btn sm" : "icon-btn bp-configure"} aria-label="Configure AI usage"
    title={labelled ? undefined : "Configure…"} onClick={() => setConfiguring(true)}>{labelled ? "Configure…" : <Icon name="gear" />}</button>;
  const [announce, setAnnounce] = useState("");
  const setDrag = (next: Drag | null) => {
    active.current = next;
    showDrag(next);
  };

  const list = display.whatShows;
  const columns = columnsOf(display, list, capsules);
  const zones = columns.map((column) => column.zone);
  const order = columns.map((column) => `${column.zone}:${column.rows.map((row) => row.id).join(",")}`).join("|");
  useFlip(board, order, "[data-k]");
  useLayoutEffect(() => {
    const wanted = refocus.current && grips.current.get(refocus.current);
    refocus.current = null;
    if (wanted && document.activeElement !== wanted) wanted.focus({ preventScroll: true });
  }, [order]);

  const columnOf = (capsule: CapsuleId, from = columns) => from.find((column) => column.rows.some((row) => row.id === capsule))!;
  const rowOf = (capsule: CapsuleId) => list.find((row) => row.id === capsule)!;
  const describe = (next: Placed[], capsule: CapsuleId, before: CapsuleZone) => {
    const column = columnOf(capsule, columnsOf(display, next, capsules));
    const at = column.rows.findIndex((row) => row.id === capsule);
    return column.zone === before
      ? `${name(capsule)} is now ${ordinal(at)} of ${column.rows.length} in ${column.label}.`
      : `${name(capsule)} moved to ${column.label}, ${ordinal(at)} of ${column.rows.length}.`;
  };
  const place = (capsule: CapsuleId, zone: CapsuleZone, index: number) => {
    const before = rowOf(capsule).zone;
    const next = moved(list, capsule, zone, index, capsules, zones);
    if (sameOrder(next, list)) return;
    refocus.current = capsule;
    onArrange(next);
    setAnnounce(describe(next, capsule, before));
  };
  const step = (capsule: CapsuleId, by: -1 | 1) => {
    const column = columnOf(capsule);
    const to = column.rows.findIndex((row) => row.id === capsule) + by;
    if (to < 0 || to >= column.rows.length) setAnnounce(`${name(capsule)} is already ${by < 0 ? "first" : "last"} in ${column.label}.`);
    else place(capsule, column.zone, to);
  };
  const across = (capsule: CapsuleId, target: Column) => {
    const at = columnOf(capsule).rows.findIndex((row) => row.id === capsule);
    place(capsule, target.zone, Math.min(at, target.rows.length));
  };
  const sideways = (capsule: CapsuleId, by: -1 | 1) => {
    const target = neighbour(columns, rowOf(capsule), by);
    if (target) across(capsule, target);
    else setAnnounce(`${name(capsule)} can’t move further ${by < 0 ? "left" : "right"}.`);
  };

  const cancel = () => {
    press.current = null;
    setDrag(null);
  };
  const keyMove = (event: KeyboardEvent<HTMLButtonElement>, capsule: CapsuleId) => {
    if (event.key === "Escape" && active.current) {
      event.preventDefault();
      event.stopPropagation();
      cancel();
      return;
    }
    const moves: Record<string, () => void> = {
      ArrowUp: () => step(capsule, -1), ArrowDown: () => step(capsule, 1), ArrowLeft: () => sideways(capsule, -1), ArrowRight: () => sideways(capsule, 1),
    };
    if (!moves[event.key] || press.current) return;
    event.preventDefault();
    moves[event.key]();
  };

  const sectionOf = (zone: CapsuleZone) => lists.current.get(zone)?.closest("section") ?? null;
  const target = (x: number, y: number) => {
    const boxes = columns.map((column) => ({ column, box: sectionOf(column.zone)?.getBoundingClientRect() }));
    const inside = boxes.find(({ box }) => box && x >= box.left && x <= box.right && y >= box.top && y <= box.bottom);
    if (inside) return inside.column;
    const distance = (box?: DOMRect) => box ? Math.hypot(Math.max(box.left - x, 0, x - box.right), Math.max(box.top - y, 0, y - box.bottom)) : Infinity;
    return boxes.reduce((best, entry) => distance(entry.box) < distance(best.box) ? entry : best).column;
  };

  const startPress = (event: PointerEvent<HTMLButtonElement>, capsule: CapsuleId) => {
    if (event.button !== 0) return;
    event.preventDefault();
    dragged.current = false;
    event.currentTarget.focus({ preventScroll: true });
    event.currentTarget.setPointerCapture?.(event.pointerId);
    const row = event.currentTarget.closest("li")?.getBoundingClientRect();
    press.current = {
      id: capsule, pointer: event.pointerId, x: event.clientX, y: event.clientY,
      grab: { x: event.clientX - (row?.left ?? 0), y: event.clientY - (row?.top ?? 0), width: row?.width ?? 0 },
    };
  };
  const movePointer = (event: PointerEvent<HTMLDivElement>) => {
    const held = press.current;
    if (!held || event.pointerId !== held.pointer || !board.current) return;
    if (!active.current) {
      if (Math.hypot(event.clientX - held.x, event.clientY - held.y) < DRAG_START) return;
      dragged.current = true;
      setMenu(null);
    }
    const column = target(event.clientX, event.clientY);
    const allowed = zonesOf(rowOf(held.id)).includes(column.zone);
    const others = (lists.current.get(column.zone) ? settledRows(lists.current.get(column.zone)!) : [])
      .filter((_, index) => column.rows[index]?.id !== held.id);
    const found = others.findIndex(({ top, height }) => event.clientY < top + height / 2);
    const index = found < 0 ? others.length : found;
    const from = column.rows.findIndex((row) => row.id === held.id);
    const still = from === index;
    const section = sectionOf(column.zone)?.getBoundingClientRect();
    const edge = index < others.length ? others[index].top : others.length ? others[others.length - 1].top + others[others.length - 1].height : null;
    const frame = board.current.getBoundingClientRect();
    setDrag({
      id: held.id, pointer: held.pointer, over: column.zone, index, allowed,
      line: allowed && !still && edge !== null && section ? edge - section.top : null,
      ghost: { left: event.clientX - held.grab.x - frame.left, top: event.clientY - held.grab.y - frame.top, width: held.grab.width },
    });
  };
  const endPointer = (event: PointerEvent<HTMLElement>, drop: boolean) => {
    const held = press.current;
    if (!held || event.pointerId !== held.pointer) return;
    const current = active.current;
    cancel();
    if (current && drop && current.allowed) place(current.id, current.over, current.index);
  };

  const menuFor = (capsule: CapsuleId) => {
    const column = columnOf(capsule);
    const row = column.rows.find((entry) => entry.id === capsule)!;
    const at = column.rows.indexOf(row);
    const left = neighbour(columns, row, -1);
    const right = neighbour(columns, row, 1);
    return [
      { label: "Move up", key: "↑", disabled: at === 0, run: () => step(capsule, -1) },
      { label: "Move down", key: "↓", disabled: at === column.rows.length - 1, run: () => step(capsule, 1) },
      ...columns.filter((entry) => entry.zone !== column.zone && zonesOf(row).includes(entry.zone)).map((entry) => ({
        label: `Move to ${entry.label}`, key: entry === left ? "←" : entry === right ? "→" : "", run: () => across(capsule, entry),
      })),
    ];
  };
  const closeMenu = (refocusGrip: boolean) => {
    const open = menu;
    setMenu(null);
    if (refocusGrip && open) grips.current.get(open)?.focus({ preventScroll: true });
  };

  const draggedRow = drag ? rowOf(drag.id) : undefined;
  const only = (column: Column) => {
    const fits = list.filter((row) => capsules.includes(row.id) && zonesOf(row).includes(column.zone)).map((row) => row.id);
    return fits.length > 0 && fits.length < list.filter((row) => capsules.includes(row.id)).length / 2 ? fits : null;
  };
  return (
    <Card id="ws-bar-shows" title="What shows" className="bp-shows"
      tools={display.whatShowsDiffers && <button type="button" className="btn sm ghost" onClick={onReset}>Use {presetName}’s capsules</button>}>
      <div ref={board} role="group" aria-label={`What shows on ${display.name}`} aria-describedby={`${id}-help`}
        className={`bp-zones${drag ? " sorting" : ""}`} style={{ gridTemplateColumns: columns.map((column) => only(column) ? "minmax(168px, .6fr)" : "minmax(0, 1fr)").join(" ") } as CSSProperties}
        onPointerMove={movePointer} onPointerUp={(event) => endPointer(event, true)} onPointerCancel={(event) => endPointer(event, false)}>
        {columns.map((column) => {
          const refuse = draggedRow && !zonesOf(draggedRow).includes(column.zone);
          return (
            <section key={column.zone} className="bp-zone" aria-labelledby={`${id}-${column.zone}`}
              data-refuse={refuse || undefined} data-over={drag?.over === column.zone || undefined}>
              <h3 className="bp-zone-h" id={`${id}-${column.zone}`}>{column.label}</h3>
              <ZoneGlyph column={column} count={column.axis === "tab" ? 3 : Math.max(columns.filter((entry) => entry.axis !== "tab").length, 2)} />
              <ul className="bp-caps" aria-labelledby={`${id}-${column.zone}`}
                ref={(element) => { if (element) lists.current.set(column.zone, element); else lists.current.delete(column.zone); }}>
                {column.rows.map((row) => {
                  const label = name(row.id);
                  return (
                    <li key={row.id} data-k={row.id} ref={row.id === "ai" ? watchAi : undefined} className={["bp-cap", row.enabled ? "" : "off", drag?.id === row.id ? "dragging" : ""].filter(Boolean).join(" ")}>
                      <span className="menu bp-move">
                        <button type="button" className="bp-grip" aria-label={`Move ${label}`} aria-describedby={`${id}-help`} title={`Move ${label}`}
                          aria-haspopup="menu" aria-expanded={menu === row.id}
                          ref={(element) => { if (element) grips.current.set(row.id, element); else grips.current.delete(row.id); }}
                          onKeyDown={(event) => keyMove(event, row.id)}
                          onPointerDown={(event) => startPress(event, row.id)}
                          onLostPointerCapture={(event) => endPointer(event, true)}
                          onClick={() => {
                            if (dragged.current) { dragged.current = false; return; }
                            setMenu(menu === row.id ? null : row.id);
                          }}><Grip /></button>
                        {menu === row.id && <MoveMenu label={`Move ${label}`} items={menuFor(row.id)} onClose={closeMenu} />}
                      </span>
                      <span className="bp-cic" aria-hidden="true"><Icon name={CAPSULE_ICON[row.id]} /></span>
                      <span className="bp-nm"><span>{label}{row.id === "ai" && !roomy && configure(false)}</span>{row.id === "ai" && <small>Uses the network</small>}</span>
                      <span className="bp-acts">{row.id === "ai" && roomy && configure(true)}
                        <Switch label={`Show ${label} on ${display.name}`} checked={row.enabled} onChange={(enabled) => onChange(row.id, enabled)} /></span>
                    </li>
                  );
                })}
                {!column.rows.length && <li className="bp-zone-empty">Drag a capsule here</li>}
              </ul>
              {only(column) && <p className="bp-zone-note">Only {listed(only(column)!.map(name))} can go here.</p>}
              {drag?.over === column.zone && drag.line !== null && <span className="bp-drop-line" aria-hidden="true" style={{ top: drag.line }} />}
            </section>
          );
        })}
        {drag && draggedRow && <div className="bp-ghost" aria-hidden="true" style={{ left: drag.ghost.left, top: drag.ghost.top }}>
          <Grip /><span className="bp-cic"><Icon name={CAPSULE_ICON[drag.id]} /></span><span>{name(drag.id)}</span>
        </div>}
      </div>
      <p className="bp-foot" id={`${id}-help`}>{WHAT_SHOWS_HELP}</p>
      <p className="visually-hidden" role="status">{announce}</p>
      {configuring && <Dialog eyebrow="Workspace bar" title="AI usage" className="ws-dialogue bp-ai-dialog" onClose={() => setConfiguring(false)}
        footer={<button type="button" className="btn ink" onClick={() => setConfiguring(false)}>Done</button>}>
        <div className="dlg-body"><AiUsageChoices /></div>
      </Dialog>}
    </Card>
  );
}
