import { Fragment, useEffect, useId, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { Grip, Icon } from "../../app/icons";
import { useFlip } from "../../app/motion";
import type { BarDisplayStatus, CapsuleId, CapsuleZone, WhatShows } from "../../bar/api";
import { widgetById } from "../../bar/widgets";
import { settledRows } from "../../workspace/rowPositions";
import { columnsOf, moved, neighbour, ordinal, sameOrder, zonesOf, type Column } from "../bar-page/arrangement";
import { listed } from "../bar-page/words";
import Said from "../themes-page/Said";
import { useSaid } from "../themes-page/useSaid";

const DRAG_START = 4;
const name = (id: CapsuleId) => widgetById(id).label;

type Place = CapsuleZone | "tray";

interface Press {
  id: CapsuleId;
  pointer: number;
  x: number;
  y: number;
  grab: { x: number; y: number };
}

interface Drag {
  id: CapsuleId;
  over: Place;
  index: number;
  allowed: boolean;
  line: number | null;
  ghost: { left: number; top: number };
}

interface Refocus {
  id: CapsuleId;
  control: "grip" | "hide" | "show";
}

interface MenuItem {
  label: string;
  key: string;
  disabled?: boolean;
  checked?: boolean;
  divide?: boolean;
  run: () => void;
}

function MoveMenu({ label, items, onClose }: {
  label: string;
  items: MenuItem[];
  onClose: (refocus: boolean) => void;
}) {
  const popup = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  useEffect(() => { close.current = onClose; });
  useEffect(() => {
    (popup.current?.querySelector<HTMLButtonElement>('[role^="menuitem"]:enabled') ?? popup.current)?.focus({ preventScroll: true });
    popup.current?.scrollIntoView?.({ block: "nearest" });
    const outside = (event: globalThis.PointerEvent) => {
      if (event.target instanceof Node && !popup.current?.parentElement?.contains(event.target)) close.current(false);
    };
    document.addEventListener("pointerdown", outside);
    return () => document.removeEventListener("pointerdown", outside);
  }, []);
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    event.stopPropagation();
    if (event.key === "Escape" || event.key === "Tab") {
      event.preventDefault();
      onClose(true);
      return;
    }
    if (!["ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    const choices = [...(popup.current?.querySelectorAll<HTMLButtonElement>('[role^="menuitem"]:enabled') ?? [])];
    if (!choices.length) return;
    const index = choices.indexOf(document.activeElement as HTMLButtonElement);
    const next = event.key === "Home" ? 0 : event.key === "End" ? choices.length - 1
      : event.key === "ArrowUp" ? (index <= 0 ? choices.length - 1 : index - 1) : (index + 1) % choices.length;
    choices[next].focus();
  };
  return (
    <div ref={popup} className="pop wd-move-menu" role="menu" aria-label={label} tabIndex={-1} onKeyDown={onKeyDown}>
      {items.map((item) => <button key={item.label} type="button" role={item.checked === undefined ? "menuitem" : "menuitemradio"} aria-checked={item.checked}
        tabIndex={-1} disabled={item.disabled} data-divide={item.divide || undefined}
        onClick={() => { onClose(true); item.run(); }}>
        {item.label}<small aria-hidden="true">{item.checked ? "✓" : item.key}</small>
      </button>)}
    </div>
  );
}

function whereItShows(row: WhatShows): string | undefined {
  if (!row.onlyOn) return undefined;
  return row.onlyOn.id ? `Only on ${row.onlyOn.name}` : `From ${row.onlyOn.name}, not connected`;
}

function WidgetName({ id, where }: { id: CapsuleId; where?: string }) {
  const widget = widgetById(id);
  const words = [widget.words, where].filter(Boolean).join(" · ");
  return (
    <>
      <span className="wd-icon" aria-hidden="true"><Icon name={widget.icon} /></span>
      <span className="wd-name"><span>{widget.label}</span>{words && <small>{words}</small>}</span>
    </>
  );
}

export interface ShowOnChoice {
  id: string;
  name: string;
}

export default function WidgetBoard({ display, capsules, displays = [], preview, onArrange, onShowOn, onConfigure }: {
  display: BarDisplayStatus;
  capsules: CapsuleId[];
  displays?: ShowOnChoice[];
  preview?: ReactNode;
  onArrange: (list: WhatShows[]) => void;
  onShowOn?: (capsule: CapsuleId, display: string | null) => void;
  onConfigure: (capsule: "ai" | "github") => void;
}) {
  const id = useId();
  const board = useRef<HTMLDivElement>(null);
  const refocus = useRef<Refocus | null>(null);
  const press = useRef<Press | null>(null);
  const dragged = useRef(false);
  const active = useRef<Drag | null>(null);
  const [drag, showDrag] = useState<Drag | null>(null);
  const [menu, setMenu] = useState<CapsuleId | null>(null);
  const [said, say] = useSaid();
  const setDrag = (next: Drag | null) => {
    active.current = next;
    showDrag(next);
  };

  const list = display.whatShows;
  const drawn = list.filter((row) => capsules.includes(row.id));
  const hidden = drawn.filter((row) => !row.enabled);
  const movable = (rows: WhatShows[]) => rows.filter((row) => row.enabled && capsules.includes(row.id)).map((row) => row.id);
  const columns = columnsOf(display, list, movable(list));
  const zones = columns.map((column) => column.zone);
  const single = columns.length === 1;
  const order = [...columns.map((column) => `${column.zone}:${column.rows.map((row) => row.id).join(",")}`), `hidden:${hidden.map((row) => row.id).join(",")}`].join("|");
  useFlip(board, order, "[data-k]");
  const controlOf = ({ id: capsule, control }: Refocus) => board.current?.querySelector<HTMLElement>(`[data-control="${control}-${capsule}"]`);
  useLayoutEffect(() => {
    const wanted = refocus.current && (controlOf(refocus.current) ?? controlOf({ ...refocus.current, control: "hide" }));
    refocus.current = null;
    if (wanted && document.activeElement !== wanted) wanted.focus({ preventScroll: true });
  }, [order]);

  const columnOf = (capsule: CapsuleId, from = columns) => from.find((column) => column.rows.some((row) => row.id === capsule));
  const rowOf = (capsule: CapsuleId) => list.find((row) => row.id === capsule)!;
  const spot = (next: WhatShows[], capsule: CapsuleId) => {
    const column = columnOf(capsule, columnsOf(display, next, movable(next)));
    const at = column?.rows.findIndex((row) => row.id === capsule) ?? 0;
    return column ? { zone: column.zone, label: column.label, at: ordinal(at), of: column.rows.length } : null;
  };
  const place = (capsule: CapsuleId, zone: CapsuleZone, index: number) => {
    const before = rowOf(capsule).zone;
    const next = moved(list, capsule, zone, index, movable(list), zones);
    if (sameOrder(next, list)) return;
    refocus.current = { id: capsule, control: "grip" };
    onArrange(next);
    const now = spot(next, capsule);
    if (now) say(now.zone === before ? `${name(capsule)} is now ${now.at} of ${now.of} in ${now.label}.` : `${name(capsule)} moved to ${now.label}, ${now.at} of ${now.of}.`);
  };
  const show = (capsule: CapsuleId, enabled: boolean) => {
    const next = list.map((row) => row.id === capsule ? { ...row, enabled } : row);
    refocus.current = { id: capsule, control: enabled ? "grip" : "show" };
    onArrange(next);
    const now = enabled ? spot(next, capsule) : null;
    say(now ? `${name(capsule)} shown in ${now.label}, ${now.at} of ${now.of}.` : `${name(capsule)} hidden.`);
  };
  const step = (capsule: CapsuleId, by: -1 | 1) => {
    const column = columnOf(capsule);
    if (!column) return;
    const to = column.rows.findIndex((row) => row.id === capsule) + by;
    if (to < 0 || to >= column.rows.length) say(`${name(capsule)} is already ${by < 0 ? "first" : "last"} in ${column.label}.`);
    else place(capsule, column.zone, to);
  };
  const across = (capsule: CapsuleId, target: Column) => {
    const at = columnOf(capsule)?.rows.findIndex((row) => row.id === capsule) ?? 0;
    place(capsule, target.zone, Math.min(at, target.rows.length));
  };
  const sideways = (capsule: CapsuleId, by: -1 | 1) => {
    const target = neighbour(columns, rowOf(capsule), by);
    if (target) across(capsule, target);
    else say(`${name(capsule)} can’t move further ${by < 0 ? "left" : "right"}.`);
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

  const placeAt = (x: number, y: number) => {
    const boxes = [...(board.current?.querySelectorAll<HTMLElement>("[data-place]") ?? [])].map((element) => ({ element, box: element.getBoundingClientRect() }));
    const distance = (box: DOMRect) => Math.hypot(Math.max(box.left - x, 0, x - box.right), Math.max(box.top - y, 0, y - box.bottom));
    return boxes.reduce((best, entry) => distance(entry.box) < distance(best.box) ? entry : best);
  };
  const startPress = (event: PointerEvent<HTMLElement>, capsule: CapsuleId) => {
    if (event.button !== 0) return;
    const pressed = (event.target as Element).closest("button, [role='menu']");
    if (pressed && pressed !== event.currentTarget) return;
    event.preventDefault();
    event.stopPropagation();
    dragged.current = false;
    controlOf({ id: capsule, control: "grip" })?.focus({ preventScroll: true });
    event.currentTarget.setPointerCapture?.(event.pointerId);
    const row = event.currentTarget.closest("li")?.getBoundingClientRect();
    press.current = { id: capsule, pointer: event.pointerId, x: event.clientX, y: event.clientY, grab: { x: event.clientX - (row?.left ?? 0), y: event.clientY - (row?.top ?? 0) } };
  };
  const movePointer = (event: PointerEvent<HTMLDivElement>) => {
    const held = press.current;
    if (!held || event.pointerId !== held.pointer || !board.current) return;
    if (!active.current) {
      if (Math.hypot(event.clientX - held.x, event.clientY - held.y) < DRAG_START) return;
      dragged.current = true;
      setMenu(null);
    }
    const frame = board.current.getBoundingClientRect();
    const ghost = { left: event.clientX - held.grab.x - frame.left, top: event.clientY - held.grab.y - frame.top };
    const { element, box } = placeAt(event.clientX, event.clientY);
    const over = element.dataset.place as Place;
    const column = columns.find((entry) => entry.zone === over);
    if (!column) return setDrag({ id: held.id, over, index: 0, allowed: over === "tray", line: null, ghost });
    const allowed = zonesOf(rowOf(held.id)).includes(column.zone);
    const rows = element.querySelector("ul");
    const others = (rows ? settledRows(rows) : []).filter((_, index) => column.rows[index]?.id !== held.id);
    const found = others.findIndex(({ top, height }) => event.clientY < top + height / 2);
    const index = found < 0 ? others.length : found;
    const still = column.rows.findIndex((row) => row.id === held.id) === index;
    const edge = index < others.length ? others[index].top : others.length ? others[others.length - 1].top + others[others.length - 1].height : null;
    setDrag({ id: held.id, over, index, allowed, line: allowed && !still && edge !== null ? edge - box.top : null, ghost });
  };
  const endPointer = (event: PointerEvent<HTMLElement>, drop: boolean) => {
    const held = press.current;
    if (!held || event.pointerId !== held.pointer) return;
    const current = active.current;
    cancel();
    if (!current || !drop || !current.allowed) return;
    if (current.over === "tray") show(current.id, false);
    else place(current.id, current.over, current.index);
  };

  const showOn = (row: WhatShows, target: ShowOnChoice | null) => {
    onShowOn?.(row.id, target?.id ?? null);
    say(target ? `${name(row.id)} shows only on ${target.name}.` : `${name(row.id)} shows on every display.`);
  };
  const showOnItems = (row: WhatShows): MenuItem[] => {
    if (!onShowOn || (displays.length < 2 && !row.onlyOn)) return [];
    const away = row.onlyOn && !row.onlyOn.id ? [{ id: row.onlyOn.value, name: `${row.onlyOn.name} (not connected)` }] : [];
    return [
      { label: "Show on every display", key: "", checked: !row.onlyOn, divide: true, run: () => { if (row.onlyOn) showOn(row, null); } },
      ...[...displays, ...away].map((target) => {
        const current = row.onlyOn?.id ? target.id === row.onlyOn.id : target.id === row.onlyOn?.value;
        return { label: `Show only on ${target.name}`, key: "", checked: current, run: () => { if (!current) showOn(row, target); } };
      }),
    ];
  };
  const menuFor = (column: Column, row: WhatShows) => {
    const at = column.rows.indexOf(row);
    const left = neighbour(columns, row, -1);
    const right = neighbour(columns, row, 1);
    return [
      { label: "Move up", key: "↑", disabled: at === 0, run: () => step(row.id, -1) },
      { label: "Move down", key: "↓", disabled: at === column.rows.length - 1, run: () => step(row.id, 1) },
      ...columns.filter((entry) => entry.zone !== column.zone && zonesOf(row).includes(entry.zone)).map((entry) => ({
        label: `Move to ${entry.label}`, key: entry === left ? "←" : entry === right ? "→" : "", run: () => across(row.id, entry),
      })),
      ...showOnItems(row),
    ];
  };
  const closeMenu = (refocusGrip: boolean) => {
    const open = menu;
    setMenu(null);
    if (refocusGrip && open) controlOf({ id: open, control: "grip" })?.focus({ preventScroll: true });
  };
  const actions = (capsule: CapsuleId) => (
    <span className="wd-acts">
      {widgetById(capsule).configurable && <button type="button" className="btn sm wd-configure" aria-label={`Configure ${name(capsule)}`} title="Configure…" onClick={() => onConfigure(capsule as "ai" | "github")}><Icon name="gear" /><span>Configure…</span></button>}
      <button type="button" className="icon-btn wd-hide" data-control={`hide-${capsule}`} aria-label={`Hide ${name(capsule)}`} title={`Hide ${name(capsule)}`} onClick={() => show(capsule, false)}><Icon name="x" /></button>
    </span>
  );

  const draggedRow = drag ? rowOf(drag.id) : undefined;
  const staying = listed(display.aroundNotch.map(name));
  const aroundNotch = `These sit either side of the notch.${staying && ` ${staying} always stay here.`}`;

  return (
    <div className="wd-board">
      <div ref={board} role="group" aria-label={`Widgets on ${display.name}`} aria-describedby={`${id}-help`} className={drag ? "wd-area sorting" : "wd-area"}
        onPointerMove={movePointer} onPointerUp={(event) => endPointer(event, true)} onPointerCancel={(event) => endPointer(event, false)}>
        <div className="wd-cols" style={{ "--columns": columns.length } as CSSProperties}>
          {preview}
          {columns.map((column) => (
            <section key={column.zone} className="wd-col" data-place={column.zone} aria-labelledby={`${id}-${column.zone}`} data-single={single || undefined} data-open={column.rows.some((row) => row.id === menu) || undefined}
              data-refuse={(draggedRow && !zonesOf(draggedRow).includes(column.zone)) || undefined} data-over={drag?.over === column.zone || undefined}>
              <h3 id={`${id}-${column.zone}`}>{column.label}</h3>
              <ul aria-labelledby={`${id}-${column.zone}`}>
                {column.rows.map((row) => (
                  <li key={row.id} data-k={row.id} className={drag?.id === row.id ? "wd-item dragging" : "wd-item"} data-open={menu === row.id || undefined}
                    onPointerDown={(event) => startPress(event, row.id)} onLostPointerCapture={(event) => endPointer(event, true)}>
                    <span className="menu wd-move">
                      <button type="button" className="wd-grip" data-control={`grip-${row.id}`} aria-label={`Move ${name(row.id)}`} aria-describedby={`${id}-help`}
                        title={`Move ${name(row.id)}`} aria-haspopup="menu" aria-expanded={menu === row.id}
                        onKeyDown={(event) => keyMove(event, row.id)} onPointerDown={(event) => startPress(event, row.id)}
                        onClick={(event) => {
                          const dropped = dragged.current && event.detail > 0;
                          dragged.current = false;
                          if (!dropped) setMenu(menu === row.id ? null : row.id);
                        }}><Grip /></button>
                      {menu === row.id && <MoveMenu label={`Move ${name(row.id)}`} items={menuFor(column, row)} onClose={closeMenu} />}
                    </span>
                    <WidgetName id={row.id} where={whereItShows(row)} />
                    {actions(row.id)}
                  </li>
                ))}
                {!column.rows.length && <li className="wd-empty">Drag a widget here</li>}
              </ul>
              {column.zone === "centre" && display.atNotch && <p className="wd-note">{aroundNotch}</p>}
              {drag?.over === column.zone && drag.line !== null && <span className="wd-drop-line" aria-hidden="true" style={{ top: drag.line }} />}
            </section>
          ))}
        </div>
        <section className="wd-tray" data-place="tray" aria-labelledby={`${id}-tray`} data-over={drag?.over === "tray" || undefined}>
          <h3 id={`${id}-tray`}>Not shown</h3>
          {hidden.map((row) => <Fragment key={row.id}>
            <button type="button" className="btn sm" data-control={`show-${row.id}`} aria-label={`Show ${name(row.id)}`} title={row.onlyOn ? `Shows only on ${row.onlyOn.name}` : undefined} onClick={() => show(row.id, true)}>
              <Icon name="plus" />{name(row.id)}
            </button>
            {widgetById(row.id).configurable && <button type="button" className="icon-btn" aria-label={`Configure ${name(row.id)}`} title="Configure…" onClick={() => onConfigure(row.id as "ai" | "github")}><Icon name="gear" /></button>}
          </Fragment>)}
          <span>{hidden.length ? "Drag a widget here to hide it." : "Everything is shown. Drag a widget here to hide it."}</span>
        </section>
        {drag && <div className="wd-ghost" aria-hidden="true" style={drag.ghost}><Grip /><WidgetName id={drag.id} /></div>}
      </div>
      <p className="visually-hidden" id={`${id}-help`}>{single ? "Press the up and down arrow keys to change the order." : "Press the arrow keys to move it up, down or to another side."}</p>
      <Said {...said} />
    </div>
  );
}
