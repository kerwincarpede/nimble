import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent as ReactKeyboardEvent, type PointerEvent as ReactPointerEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Icon } from "../app/icons";
import { keyLabel, keyName } from "../app/keys";
import { useHost } from "../app/platform";
import { useToast } from "../app/toast";
import NimbleMark from "../app/NimbleMark";
import HyperMark from "../app/HyperMark";
import type { Platform } from "../runtime/types";
import { hyperKeySlotCode, hyperModifiersLabel } from "./hyperOptions";
import { KINDS, KIND_ICONS, capLabel, duplicateKeys, kindOf, labelOf, type Kind } from "./keymap";
import { clipboardCommand, typingAt } from "./clipboard";
import KeyboardPicker from "./KeyboardPicker";
import { keyboardBoard, triggerCode, type Slot } from "./layout";
import { isNamedKey, keyCap, keySpoken, keyText } from "./menuKeys";
import { breadcrumbs, itemsAt } from "./navigation";
import { triggerPhrase } from "./triggers";
import { leaderName, type HyperKey, type Leader, type MenuItem } from "./types";
import { useKeyboard } from "./useKeyboard";

export interface DirectKey {
  label: string;
  name: string;
}

type MapKind = Kind | "workspace";

export interface Copied {
  label: string;
  kind: MapKind;
}

const DIRECT_KIND = { kind: "workspace", name: "Workspace", does: "Workspace or window action" } as const;

function tagOf(kind: MapKind | null) {
  return kind === "snippet" ? "snippets" : kind;
}

function iconOf(kind: MapKind) {
  return kind === "workspace" ? "tiles" : KIND_ICONS[kind];
}

interface Props {
  leader: Leader;
  leaders: Leader[];
  path: string[];
  selectedKey: string | null;
  adding: string | null;
  direction: number;
  onPath: (path: string[]) => void;
  onSelect: (key: string) => void;
  onOpen: (key: string) => void;
  onFree: (key: string | null) => void;
  onAdd: (key: string, kind: Kind) => void;
  hyper?: boolean | HyperKey;
  hyperIncludeShift?: boolean;
  onHyper?: () => void;
  clipboard?: MenuItem | null;
  onCopy?: (key: string) => void;
  onCut?: (key: string) => void;
  onPaste?: (key: string | null) => void;
  onDelete?: (key: string) => void;
  onMoveKey?: (from: string, to: string) => void;
  direct?: ReadonlyMap<string, DirectKey>;
  onAddDirect?: (key: string) => void;
  directOnly?: boolean;
  copied?: Copied | null;
  allowAdd?: boolean;
  tools?: ReactNode;
  heldCodes?: readonly string[];
  usedKeys?: readonly string[];
  shiftKeys?: { shown: boolean; onPress: (held: boolean) => void };
}

const DRAG_START = 6;

function moveInMenu(event: ReactKeyboardEvent<HTMLElement>) {
  const items = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('[role="menuitem"]:not(:disabled)')];
  const at = items.indexOf(event.target as HTMLButtonElement);
  const last = items.length - 1;
  const next = { ArrowDown: at < 0 || at === last ? 0 : at + 1, ArrowUp: at <= 0 ? last : at - 1, Home: 0, End: last }[event.key];
  if (next === undefined || !items.length) return;
  event.preventDefault();
  items[next].focus();
}

interface Dragging {
  from: string;
  label: string;
  cap: string;
  kind: MapKind;
  over: string | null;
  x: number;
  y: number;
}

interface Mark {
  leader: Leader;
  me: boolean;
  text: string;
}

function chordModifiers(trigger: Leader["trigger"], platform: Platform): string {
  if (trigger.mode !== "shortcut" || !trigger.key.includes("+")) return "";
  const main = trigger.key.split("+").pop() ?? "";
  const label = keyLabel(trigger.key, platform);
  const name = keyName(main, platform);
  return (label.endsWith(name) ? label.slice(0, -name.length) : "").replace(/\+$/, "");
}

function tight(cap: string, width = 1): string {
  return width <= 1.5 && [...cap].length > 4 ? " tight" : "";
}

function sized(slot: Slot | undefined, cap: string): string {
  if (!slot) return tight(cap);
  return `${slot.w > 1.5 ? " wide" : ""}${slot.h < 1 ? " short" : ""}${tight(cap, slot.w)}`;
}

export default function KeyboardMap({ leader, leaders, path, selectedKey, adding, direction, onPath, onSelect, onOpen, onFree, onAdd, hyper = false, hyperIncludeShift = true, onHyper, clipboard = null, onCopy, onCut, onPaste, onDelete, onMoveKey, direct, onAddDirect, directOnly = false, copied, allowAdd = true, tools, heldCodes = [], usedKeys = [], shiftKeys }: Props) {
  const { platform } = useHost();
  const level = itemsAt(leader.items, path) ?? [];
  const hyperRoot = leader.trigger.mode === "hyper" && !path.length;
  const dup = duplicateKeys(level);
  const crumbs = [leaderName(leader), ...breadcrumbs(leader.items, path)];
  const [keyboard, setKeyboard] = useKeyboard(platform);
  const toast = useToast();
  const board = keyboardBoard(platform, keyboard);
  const slots = board.slots;
  const onMap = new Set(slots.map((slot) => slot.key).filter(Boolean));
  const others = [...new Set([...usedKeys, ...level.map((item) => item.key), ...(direct?.keys() ?? [])])].filter((key) => !onMap.has(key));
  const marks = new Map<string, Mark[]>();
  for (const other of leaders) {
    if (!other.trigger.key || other.trigger.mode === "hyper") continue;
    const code = triggerCode(other.trigger.key);
    const me = other.id === leader.id;
    const mods = chordModifiers(other.trigger, platform);
    const text = `${mods ? `${mods} ` : ""}${me ? "Leader" : other.name}`;
    marks.set(code, [...(marks.get(code) ?? []), { leader: other, me, text }]);
  }
  for (const code of heldCodes) marks.set(code, [{ leader, me: true, text: "Leader" }, ...(marks.get(code) ?? [])]);
  const held: Copied | null = copied ?? (clipboard && { label: labelOf(clipboard), kind: kindOf(clipboard, platform) });
  const kinds = [...(direct ? [DIRECT_KIND] : []), ...KINDS.filter(({ kind }) => tagOf(kind) === kind)];
  const [only, setOnly] = useState<MapKind | null>(null);
  const popover = useRef<HTMLDivElement>(null);
  const wrap = useRef<HTMLDivElement>(null);
  const [dragging, setDragging] = useState<Dragging | null>(null);
  const [context, setContext] = useState<{ key: string; x: number; y: number } | null>(null);
  const contextMenu = useRef<HTMLDivElement>(null);
  const dropped = useRef(false);
  const selectedItem = selectedKey ? level.find((item) => item.key === selectedKey) : undefined;
  const focusKey = (ch: string) => wrap.current?.querySelector<HTMLElement>(`[data-key="${CSS.escape(ch)}"]`)?.focus();
  const fromContext = (run?: (key: string) => void) => {
    if (!context) return;
    setContext(null);
    focusKey(context.key);
    run?.(context.key);
  };
  let index = 0;

  useLayoutEffect(() => {
    const pop = popover.current;
    if (!pop || !adding) return;
    const place = () => {
      const anchor = wrap.current?.querySelector<HTMLElement>(`[data-key="${CSS.escape(adding)}"]`);
      if (!anchor) return;
      const box = anchor.getBoundingClientRect();
      const margin = 8;
      const below = box.bottom + 10;
      const above = box.top - 10 - pop.offsetHeight;
      const top = below + pop.offsetHeight <= window.innerHeight - margin || above < margin ? below : above;
      pop.style.left = `${Math.max(margin, Math.min(box.left, window.innerWidth - pop.offsetWidth - margin))}px`;
      pop.style.top = `${Math.max(margin, Math.min(top, window.innerHeight - pop.offsetHeight - margin))}px`;
    };
    place();
    window.addEventListener("resize", place);
    window.addEventListener("scroll", place, true);
    return () => {
      window.removeEventListener("resize", place);
      window.removeEventListener("scroll", place, true);
    };
  }, [adding]);
  useEffect(() => {
    popover.current?.querySelector<HTMLButtonElement>("button")?.focus();
  }, [adding]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const command = clipboardCommand(event, platform === "macos");
      if (!command || event.defaultPrevented || typingAt(event.target) || window.getSelection()?.toString()) return;
      const key = selectedItem?.key ?? (selectedKey && direct?.has(selectedKey) ? selectedKey : undefined);
      const run = command === "paste" ? (held && onPaste ? () => onPaste(adding) : null) : key ? () => (command === "cut" ? onCut : onCopy)?.(key) : null;
      if (!run) return;
      event.preventDefault();
      run();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  useLayoutEffect(() => {
    const menu = contextMenu.current;
    if (!menu || !context) return;
    const margin = 8;
    menu.style.left = `${Math.max(margin, Math.min(context.x, window.innerWidth - menu.offsetWidth - margin))}px`;
    menu.style.top = `${Math.max(margin, Math.min(context.y, window.innerHeight - menu.offsetHeight - margin))}px`;
    menu.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
  }, [context]);
  useEffect(() => {
    if (!context) return;
    const away = (event: Event) => {
      if (!contextMenu.current?.contains(event.target instanceof Node ? event.target : null)) setContext(null);
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      setContext(null);
      focusKey(context.key);
    };
    document.addEventListener("pointerdown", away);
    document.addEventListener("keydown", escape, true);
    return () => {
      document.removeEventListener("pointerdown", away);
      document.removeEventListener("keydown", escape, true);
    };
  }, [context]);

  useEffect(() => {
    if (!adding) return;
    const away = (event: Event) => {
      const target = event.target instanceof Element ? event.target : null;
      if (popover.current?.contains(target) || target?.closest(".kk.free")) return;
      onFree(null);
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      onFree(null);
      focusKey(adding);
    };
    document.addEventListener("pointerdown", away);
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("pointerdown", away);
      document.removeEventListener("keydown", escape);
    };
  }, [adding, onFree]);

  const pressKey = (event: ReactPointerEvent<HTMLButtonElement>, ch: string, { label, kind }: Copied, cap: string) => {
    if (!onMoveKey || !event.isPrimary || event.button !== 0) return;
    const start = { x: event.clientX, y: event.clientY, id: event.pointerId };
    let active = false;
    const keyAt = (x: number, y: number) => {
      const found = document.elementFromPoint?.(x, y)?.closest<HTMLElement>("[data-key]");
      return found && wrap.current?.contains(found) && found.dataset.key !== ch ? found.dataset.key ?? null : null;
    };
    const move = (next: PointerEvent) => {
      if (next.pointerId !== start.id) return;
      if (!active && Math.hypot(next.clientX - start.x, next.clientY - start.y) < DRAG_START) return;
      active = true;
      onFree(null);
      setDragging({ from: ch, label, cap, kind, over: keyAt(next.clientX, next.clientY), x: next.clientX, y: next.clientY });
    };
    const finish = (next: PointerEvent, drop: boolean) => {
      if (next.pointerId !== start.id) return;
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("keydown", escape, true);
      if (!active) return;
      dropped.current = true;
      setTimeout(() => { dropped.current = false; }, 0);
      setDragging(null);
      const target = drop ? keyAt(next.clientX, next.clientY) : null;
      if (target) onMoveKey(ch, target);
    };
    const up = (next: PointerEvent) => finish(next, true);
    const cancel = (next: PointerEvent) => finish(next, false);
    const escape = (next: KeyboardEvent) => {
      if (next.key !== "Escape" || !active) return;
      next.stopPropagation();
      active = false;
      setDragging(null);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("keydown", escape, true);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", cancel);
    window.addEventListener("keydown", escape, true);
  };

  const leaderBadges = (found: Mark[] | undefined) =>
    found?.length ? (
      <span className="kk-lds" aria-hidden="true">
        {(found ?? []).map(({ leader: other, me, text }) => (
          <span key={other.id} className={`kk-ld${me ? " me" : ""}`}>{text}</span>
        ))}
      </span>
    ) : null;
  const leaderWords = (found: Mark[] | undefined) =>
    (found ?? []).map(({ leader: other, me }) => `, ${me ? "this leader's key" : `${other.name} leader's key`}: ${triggerPhrase(other.trigger, platform)}`).join("");
  const markClass = (found: Mark[] | undefined) => (found?.some((mark) => mark.me) ? " leadk" : found?.length ? " oleadk" : "");

  const place = (slot: Slot): CSSProperties => ({ "--x": slot.x, "--y": slot.y, "--w": slot.w, "--h": slot.h } as CSSProperties);

  const key = (ch: string, item: MenuItem | undefined, slot?: Slot) => {
    const i = index++;
    const bound = direct?.get(ch);
    const kind = item ? kindOf(item, platform) : bound ? "workspace" : null;
    const label = item ? capLabel(item) : bound?.label ?? "";
    const name = item ? `${KINDS.find((k) => k.kind === kind)?.name}, ${labelOf(item)}` : bound?.name ?? "free";
    const assigned = !!item || !!bound;
    const selected = assigned ? selectedKey === ch : adding === ch;
    const found = slot ? marks.get(slot.code) : undefined;
    const locked = !allowAdd && !assigned;
    const cap = slot?.cap ?? keyCap(ch, platform);
    const drag = dragging?.from === ch ? " lifted" : dragging?.over === ch ? (assigned ? " swap-to" : " drop-to") : "";
    return (
      <button
        key={slot?.code ?? `other-${ch}`}
        type="button"
        className={`kk ${assigned ? `typed ty-${kind}` : "free"}${only && tagOf(kind) !== only ? " dim" : ""}${selected ? " sel" : ""}${item && dup.has(ch) ? " dup" : ""}${markClass(found)}${sized(slot, cap)}${drag}`}
        style={{ "--i": i, ...(slot ? place(slot) : {}) } as CSSProperties}
        aria-label={`${hyperRoot ? "Hyper + " : ""}${slot?.name ?? keySpoken(ch, platform)}, ${name}${leaderWords(found)}`}
        aria-pressed={selected || undefined}
        title={item ? label : bound?.name}
        disabled={locked && !shiftKeys}
        aria-disabled={locked || undefined}
        data-key={ch}
        onPointerDown={kind ? (event) => pressKey(event, ch, { label, kind }, cap) : undefined}
        onClick={() => {
          if (dropped.current || locked) return;
          if (assigned) onSelect(ch);
          else onFree(adding === ch ? null : ch);
        }}
        onDoubleClick={() => item?.type === "submenu" && onOpen(ch)}
        onContextMenu={(event) => {
          if (!allowAdd || (!onCopy && !onPaste && !onDelete)) return;
          event.preventDefault();
          window.getSelection()?.removeAllRanges();
          if (assigned) {
            onSelect(ch);
            onFree(null);
            setContext({ key: ch, x: event.clientX, y: event.clientY });
          } else {
            setContext(null);
            onFree(ch);
          }
        }}
      >
        <span className="kk-l">{cap}</span>
        {assigned && <span className="kk-n">{label}</span>}
        {item?.type === "submenu" && <span className="kk-sub">▸</span>}
        {leaderBadges(found)}
      </button>
    );
  };

  const modifier = platform === "macos" ? "⌘" : "Ctrl+";
  const hyperSlot = hyper === true ? "CapsLock" : hyper ? hyperKeySlotCode(hyper) : null;
  const hyperMods = hyperModifiersLabel(hyperIncludeShift, platform);

  const shiftKey = (slot: Slot, { shown, onPress }: NonNullable<Props["shiftKeys"]>) => {
    const found = marks.get(slot.code);
    return (
      <button
        key={slot.code}
        type="button"
        className={`kk trig shift-key${markClass(found)}${sized(slot, slot.cap)}`}
        style={place(slot)}
        aria-label={`${slot.name}, show the Shift keys${leaderWords(found?.filter(({ me }) => !me))}`}
        aria-pressed={shown}
        title={shown ? "Hide the Shift keys" : "Show the Shift keys"}
        onClick={(event) => onPress(event.shiftKey)}
      >
        <span className="kk-l">{slot.cap}</span>
        {leaderBadges(found)}
      </button>
    );
  };

  const fixed = (slot: Slot) => {
    if (shiftKeys && (slot.code === "ShiftLeft" || slot.code === "ShiftRight")) return shiftKey(slot, shiftKeys);
    const found = marks.get(slot.code);
    const why = slot.reserved ? `kept in every menu: ${slot.reserved}` : "not used in menus";
    const isHyper = hyperSlot !== null && slot.code === hyperSlot;
    const trigger = !slot.reserved && (!!found?.length || isHyper);
    const cap = trigger && slot.code === "CapsLock" ? keyName(slot.code, platform) : slot.cap;
    const hyperLead = isHyper && leader.trigger.mode === "hyper";
    return (
      <button
        key={slot.code}
        type="button"
        disabled={!isHyper || !onHyper}
        onClick={isHyper ? onHyper : undefined}
        className={`kk ${slot.reserved ? "rsv" : trigger ? "trig" : "na"}${isHyper ? " hyper-trigger" : ""}${hyperLead ? " leadk" : markClass(found)}${sized(slot, cap)}`}
        style={place(slot)}
        aria-label={`${slot.name}, ${why}${isHyper ? `, Hyper: hold it with a key for ${hyperMods}` : ""}${hyperLead ? ", this leader's key" : ""}${leaderWords(found)}`}
        title={isHyper ? `Hyper: hold it with another key for ${hyperMods}. Click to assign shortcuts.` : slot.reserved ? `${slot.reserved}: kept in every menu` : "Menus can't use this key"}
      >
        <span className="kk-l">{cap}</span>
        {slot.reserved && <span className="kk-n">{slot.reserved}</span>}
        {isHyper && <span className="kk-n hyper-label" aria-hidden="true"><HyperMark size={12} /><span>Hyper</span></span>}
        {leaderBadges(found)}
      </button>
    );
  };

  return (
    <>
      <div className="map-head">
        <div className="map-title">
          <h2>Keyboard map</h2>
          <nav className="crumbs" aria-label="Menu path">
            {crumbs.map((crumb, i) => (
              <span key={i} className="crumb-wrap">
                {i > 0 && <span className="sep">›</span>}
                <button type="button" className="crumb" aria-current={i === crumbs.length - 1 ? "location" : undefined} onClick={() => onPath(path.slice(0, i))}>
                  {i === 0 && (leader.trigger.mode === "hyper" ? <HyperMark size={14} /> : <NimbleMark size={12} />)}
                  {crumb}
                </button>
              </span>
            ))}
          </nav>
        </div>
        {tools}
        <div className="map-tools">
          <div className="kind-tags" role="group" aria-label="Show only">
            {kinds.map(({ kind, name }) => (
              <button key={kind} type="button" className={`kind-tag ty-${kind}`} aria-pressed={only === kind} onClick={() => setOnly(only === kind ? null : kind)}>
                {name}
              </button>
            ))}
          </div>
          <KeyboardPicker platform={platform} keyboard={keyboard} onChange={(next) => void setKeyboard(next).catch((reason: unknown) => toast(String(reason), "warn"))} />
        </div>
      </div>
      <div className="kbwrap" ref={wrap}>
        <div key={path.join(" ")} className={`kbmap${direction ? " enter" : ""}${path.length ? " inmenu" : ""}`} lang="en" style={{ "--cols": board.width, "--rows": board.height, "--from": `${direction * 14}px` } as CSSProperties} role="group" aria-label="Keys in this menu">
          <div className="kbfull">
            {slots.map((slot) => (slot.key ? key(slot.key, level.find((item) => item.key === slot.key), slot) : fixed(slot)))}
          </div>
          {others.length > 0 && (
            <div className="kbrow other">
              <span>Other keys</span>
              {others.map((ch) => key(ch, level.find((item) => item.key === ch)))}
            </div>
          )}
        </div>
        {dragging && createPortal(
          <div className={`kk-ghost ty-${dragging.kind}`} style={{ left: dragging.x, top: dragging.y } as CSSProperties} aria-hidden="true">
            <span className="kk-l">{dragging.cap}</span>
            <span className="kk-n">{dragging.label}</span>
          </div>,
          document.body,
        )}
        {context && createPortal(
          <div className="kpop kctx" ref={contextMenu} role="menu" onKeyDown={(event) => (event.key === "Tab" ? fromContext() : moveInMenu(event))} aria-label={`Key ${isNamedKey(context.key) ? keySpoken(context.key, platform) : context.key}`}>
            {level.find((item) => item.key === context.key)?.type === "submenu" && (
              <>
                <button type="button" role="menuitem" className="kt" onClick={() => { setContext(null); onOpen(context.key); }}>
                  <Icon name="menu" /><span>Open menu</span><span />
                </button>
                <hr className="kctx-sep" />
              </>
            )}
            <button type="button" role="menuitem" className="kt" disabled={!onCopy} onClick={() => fromContext(onCopy)}>
              <Icon name="copy" /><span>Copy</span><kbd className="kc xs">{modifier}C</kbd>
            </button>
            <button type="button" role="menuitem" className="kt" disabled={!onCut} onClick={() => fromContext(onCut)}>
              <Icon name="cut" /><span>Cut</span><kbd className="kc xs">{modifier}X</kbd>
            </button>
            <button type="button" role="menuitem" className="kt" disabled={!held || !onPaste} title={held ? `Replace this key with ${held.label}` : "Copy a key first"} onClick={() => fromContext(onPaste)}>
              <Icon name="paste" /><span>{held ? <>Paste <b>{held.label}</b></> : "Paste"}</span><span />
            </button>
            <hr className="kctx-sep" />
            <button type="button" role="menuitem" className="kt danger" disabled={!onDelete} onClick={() => fromContext(onDelete)}>
              <Icon name="trash" /><span>Delete</span><span />
            </button>
          </div>,
          document.body,
        )}
        {adding && createPortal(
          <div className="kpop" ref={popover} role="menu" onKeyDown={(event) => {
            if (event.key !== "Tab") return moveInMenu(event);
            onFree(null);
            focusKey(adding);
          }} aria-label={`Add on ${isNamedKey(adding) ? keySpoken(adding, platform) : adding}`}>
            <div className="kp-h"><kbd className="kc sm">{keyText(adding, platform)}</kbd><span>What should <b>{keyText(adding, platform)}</b> do?</span></div>
            {held && onPaste && (
              <button type="button" role="menuitem" className="kt" onClick={() => {
                onPaste(adding);
                focusKey(adding);
              }}>
                <span className={`tyb ty-${held.kind}`}><Icon name={iconOf(held.kind)} /></span>
                <span>Paste <b>{held.label}</b></span>
              </button>
            )}
            {onAddDirect && (
              <button type="button" role="menuitem" className="kt" onClick={() => {
                onAddDirect(adding);
                focusKey(adding);
              }}>
                <span className="tyb ty-workspace"><Icon name={iconOf("workspace")} /></span>
                <span>{DIRECT_KIND.does}</span>
              </button>
            )}
            {!directOnly && KINDS.map(({ kind, does }) => (
              <button key={kind} type="button" role="menuitem" className="kt" onClick={() => {
                onAdd(adding, kind);
                focusKey(adding);
              }}>
                <span className={`tyb ty-${kind}`}><Icon name={KIND_ICONS[kind]} /></span>
                <span>{does}</span>
              </button>
            ))}
            <button type="button" role="menuitem" className="kt" onClick={() => {
              onFree(null);
              focusKey(adding);
            }}>
              <span />
              <span className="faint">Cancel</span>
            </button>
          </div>,
          document.body,
        )}
      </div>
      <p className="kbhint">
        {"Click a key to edit it, or a dashed key to add one. Drag a key to move it, or right-click it to copy, paste or delete. A kind's tag shows only its keys. Double-click a menu to open it. Striped keys are kept for every menu, and a tagged key opens a leader."}
        {shiftKeys && " Click Shift on the map, or hold Shift, to see the Shift keys."}
        {path.length > 0 && <> <kbd className="kc xs">⌫</kbd> or a breadcrumb goes up.</>}
      </p>
    </>
  );
}
