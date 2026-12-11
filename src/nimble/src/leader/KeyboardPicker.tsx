import { Fragment, useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent } from "react";
import { Icon } from "../app/icons";
import { PLATFORM_NAMES, type Platform } from "../runtime/types";
import { KEYBOARDS, type Keyboard } from "./layout";

const EDGE = 8;
const SHORTEST = 160;

/** The bottom edge the menu must stay above: the nearest ancestor that clips its overflow, or the window. */
function clipBottom(from: HTMLElement): number {
  for (let node = from.parentElement; node; node = node.parentElement) {
    const style = getComputedStyle(node);
    if ([style.overflow, style.overflowY].some((value) => value && value !== "visible")) return node.getBoundingClientRect().bottom;
  }
  return window.innerHeight;
}

export default function KeyboardPicker({ platform, keyboard, onChange }: { platform: Platform; keyboard: Keyboard; onChange: (keyboard: Keyboard) => void }) {
  const [open, setOpen] = useState(false);
  const [maxHeight, setMaxHeight] = useState<number | null>(null);
  const menu = useRef<HTMLDivElement>(null);
  const wrap = useRef<HTMLDivElement>(null);
  const chip = useRef<HTMLButtonElement>(null);
  const choices = KEYBOARDS[platform];
  const current = choices.find(({ id }) => id === keyboard) ?? choices[choices.length - 1];

  // The menu lists up to nine boards, more than a short map pane shows; it scrolls within the room it has.
  useLayoutEffect(() => {
    const pop = menu.current;
    if (!open || !pop) return;
    setMaxHeight(Math.max(SHORTEST, Math.floor(clipBottom(pop) - pop.getBoundingClientRect().top - EDGE)));
  }, [open]);

  useEffect(() => {
    if (!open) return;
    wrap.current?.querySelector<HTMLElement>('[aria-checked="true"]')?.focus();
    const away = (event: Event) => {
      if (!(event.target instanceof Node && wrap.current?.contains(event.target))) setOpen(false);
    };
    document.addEventListener("pointerdown", away);
    return () => document.removeEventListener("pointerdown", away);
  }, [open, maxHeight]);

  const close = () => {
    setOpen(false);
    chip.current?.focus();
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape") {
      event.stopPropagation();
      close();
      return;
    }
    if (event.key === "Tab") {
      close();
      return;
    }
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    const items = [...(wrap.current?.querySelectorAll<HTMLElement>('[role="menuitemradio"]') ?? [])];
    const at = items.indexOf(document.activeElement as HTMLElement);
    const step = event.key === "ArrowDown" ? 1 : -1;
    items[(at + step + items.length) % items.length]?.focus();
  };

  return (
    <div className="kb-pick" ref={wrap}>
      <button ref={chip} type="button" className="chip" aria-haspopup="menu" aria-expanded={open} aria-label={`Keyboard: ${current.name}`} onClick={() => setOpen(!open)}>
        <Icon name="key" />
        <span className="chip-t">{current.short ?? current.name}</span>
        <Icon name="chev" className="chev" />
      </button>
      {open && (
        <div ref={menu} className="pop kb-pop" role="menu" aria-label="Keyboard" onKeyDown={onKeyDown} style={maxHeight === null ? undefined : { maxHeight, overflowY: "auto" }}>
          <p className="pop-h">Keyboards for {PLATFORM_NAMES[platform]}</p>
          {choices.map(({ id, name, about, group }, at) => (
            <Fragment key={id}>
              {group && group !== choices[at - 1]?.group && (
                <p className="pop-h" role="presentation">
                  {group}
                </p>
              )}
              <button
                type="button"
                role="menuitemradio"
                aria-checked={id === current.id}
                className="opt"
                onClick={() => {
                  onChange(id);
                  close();
                }}
              >
                <span>
                  <b>{name}</b>
                  <small>{about}</small>
                </span>
                <Icon name="check" className="kb-tick" />
              </button>
            </Fragment>
          ))}
        </div>
      )}
    </div>
  );
}
