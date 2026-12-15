import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Icon } from "../../app/icons";
import { moveRadio } from "../../app/radioGroup";
import { SectionHead } from "./SectionHead";
import { scrollToShow, SHELF_GAP, shelfView, type ShelfView } from "./shelfView";
import type { Undo } from "./useChanges";

export interface ShelfItem {
  id: string;
  name: string;
  art: ReactNode;
  line?: string;
  tag?: string;
  unreadable?: string;
  blocked?: string;
}

function ShelfCard({ item, checked, focusable, onChoose, onPreview }: {
  item: ShelfItem;
  checked: boolean;
  focusable: boolean;
  onChoose: () => void;
  onPreview?: (id: string | null) => void;
}) {
  const id = useId();
  const { name, art, line, tag, unreadable, blocked } = item;
  const off = blocked ?? unreadable;
  const text = blocked ?? line;
  const preview = () => onPreview?.(off ? null : item.id);
  return (
    <button type="button" className="tp-card" role="radio" aria-checked={checked} aria-disabled={off ? true : undefined} tabIndex={focusable ? 0 : -1}
      aria-label={unreadable ? `${name}, can’t be read` : name} title={off}
      aria-describedby={[text && `${id}-line`, tag && `${id}-tag`].filter(Boolean).join(" ") || undefined}
      data-unreadable={unreadable ? true : undefined} onClick={off ? undefined : onChoose} onPointerEnter={preview} onFocus={preview}>
      <span className="tp-art">{art}</span>
      <span className="tp-name">
        <span>{name}</span>
        {tag && <span id={`${id}-tag`} className="tp-tag">{tag}</span>}
        {blocked && <span className="map-tag warn">Unavailable</span>}
        {checked && <Icon name="check" className="tp-check" />}
      </span>
      {text && <span id={`${id}-line`} className="tp-line">{text}</span>}
    </button>
  );
}

export default function Shelf({ id, title, scope, items, value, more, wrap = false, undo, onChoose, onPreview, children }: {
  id: string;
  title: string;
  scope: string;
  items: ShelfItem[];
  value: string;
  more: string;
  wrap?: boolean;
  undo?: Undo;
  onChoose: (id: string) => void;
  onPreview?: (id: string | null) => void;
  children?: ReactNode;
}) {
  const shelf = useRef<HTMLDivElement>(null);
  const target = useRef<number | null>(null);
  const [view, setView] = useState<ShelfView>({ first: 1, last: items.length, shown: items.length, fits: true });
  const [settled, setSettled] = useState(false);
  const count = items.length;
  const measured = useCallback(() => {
    const element = shelf.current;
    const card = element?.querySelector<HTMLElement>(".tp-card")?.offsetWidth ?? 0;
    return { card, view: shelfView({ count, scroll: element?.scrollLeft ?? 0, width: element?.clientWidth ?? 0, card }) };
  }, [count]);
  const measure = useCallback(() => {
    const { view: next } = measured();
    if (target.current === next.first - 1) target.current = null;
    setView((current) => current.first === next.first && current.last === next.last && current.fits === next.fits && current.shown === next.shown ? current : next);
  }, [measured]);
  const index = items.findIndex((item) => item.id === value);

  useLayoutEffect(() => {
    const { card, view: now } = measured();
    const left = index < 0 ? null : scrollToShow({ index, view: now, card });
    if (!shelf.current || left === null) return;
    target.current = null;
    shelf.current.scrollLeft = left;
  }, [index, measured]);
  useEffect(() => {
    const frame = requestAnimationFrame(() => setSettled(true));
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
    if (shelf.current) observer?.observe(shelf.current);
    return () => {
      cancelAnimationFrame(frame);
      observer?.disconnect();
    };
  }, [measure]);

  const turn = (step: 1 | -1) => {
    const { card, view: now } = measured();
    const first = Math.min(Math.max((target.current ?? now.first - 1) + step * now.shown, 0), count - now.shown);
    target.current = first;
    if (shelf.current) shelf.current.scrollLeft = first * (card + SHELF_GAP);
  };
  const forget = () => { target.current = null; };
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    forget();
    if (event.key !== "Home" && event.key !== "End") return moveRadio(event);
    event.preventDefault();
    const radios = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('[role="radio"]:not([aria-disabled="true"])')];
    const target = event.key === "Home" ? radios[0] : radios[radios.length - 1];
    target?.focus();
    target?.click();
  };
  const usable = (item: ShelfItem) => !item.blocked && !item.unreadable;
  const stop = items.find((item) => item.id === value && usable(item)) ?? items.find(usable);
  const atStart = view.first <= 1;
  const atEnd = view.last >= count;

  return (
    <section id={id} tabIndex={-1} className="tp-section" aria-labelledby={`${id}-title`}>
      <SectionHead id={id} title={title} scope={scope} undo={undo}>
        {!wrap && !view.fits && <span className="tp-turn">
          <span>{view.first}–{view.last} of {count}</span>
          <button type="button" className="icon-btn" aria-label={`Previous ${more}`} aria-disabled={atStart || undefined} onClick={atStart ? undefined : () => turn(-1)}><Icon name="back" /></button>
          <button type="button" className="icon-btn" aria-label={`Next ${more}`} aria-disabled={atEnd || undefined} onClick={atEnd ? undefined : () => turn(1)}><Icon name="chev" /></button>
        </span>}
      </SectionHead>
      <div className="tp-shelf-box">
        <div ref={shelf} className="tp-shelf" data-wrap={wrap || undefined} role="radiogroup" aria-labelledby={`${id}-title`} data-settled={settled || undefined} onKeyDown={onKeyDown} onScroll={measure} onWheel={forget} onPointerDown={forget}
          onPointerLeave={() => onPreview?.(null)} onBlur={(event) => { if (!event.currentTarget.contains(event.relatedTarget)) onPreview?.(null); }}>
          {items.map((item) => <ShelfCard key={item.id} item={item} checked={item.id === value} focusable={item === stop}
            onChoose={() => onChoose(item.id)} onPreview={onPreview} />)}
        </div>
      </div>
      {children}
    </section>
  );
}
