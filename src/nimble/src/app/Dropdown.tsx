import { useEffect, useId, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Icon } from "./icons";
import "./dropdown.css";

export interface DropdownOption {
  value: string;
  label: string;
  detail?: string;
  mark?: ReactNode;
}

const TYPING_PAUSE_MS = 700;
const EDGE = 8;
const WIDEST = 440;

export default function Dropdown({ id, label, value, options, onChange, className = "", disabled }: {
  id?: string;
  label?: string;
  value: string;
  options: DropdownOption[];
  onChange: (value: string) => void;
  className?: string;
  disabled?: boolean;
}) {
  const listId = useId();
  const [active, setActive] = useState<number | null>(null);
  const [place, setPlace] = useState<CSSProperties>({});
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const typed = useRef({ text: "", at: 0 });
  const chosen = options.findIndex((option) => option.value === value);
  const current = options[chosen];
  const open = active !== null;

  useLayoutEffect(() => {
    if (!open || !button.current) return;
    const box = button.current.getBoundingClientRect();
    const below = window.innerHeight - box.bottom - EDGE;
    const above = box.top - EDGE;
    const up = below < Math.min(240, list.current?.scrollHeight ?? 0) && above > below;
    const room = window.innerWidth - 2 * EDGE;
    const minWidth = Math.min(Math.max(box.width, 180), room);
    const maxWidth = Math.min(Math.max(minWidth, WIDEST), room);
    const width = Math.max(minWidth, Math.min(maxWidth, (list.current?.offsetWidth ?? 0) + 1));
    setPlace({
      left: Math.max(EDGE, Math.min(box.left, window.innerWidth - width - EDGE)),
      width,
      maxHeight: Math.min(320, (up ? above : below) - 4),
      ...(up ? { bottom: window.innerHeight - box.top + 4 } : { top: box.bottom + 4 }),
    });
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const outside = (event: Event) => {
      if (!(event.target instanceof Node) || (!button.current?.contains(event.target) && !list.current?.contains(event.target))) setActive(null);
    };
    const scrolled = (event: Event) => {
      if (event.target instanceof Node && list.current?.contains(event.target)) return;
      setActive(null);
    };
    const resized = () => setActive(null);
    document.addEventListener("pointerdown", outside);
    document.addEventListener("scroll", scrolled, true);
    window.addEventListener("resize", resized);
    return () => {
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("scroll", scrolled, true);
      window.removeEventListener("resize", resized);
    };
  }, [open]);

  useEffect(() => {
    if (active !== null) document.getElementById(`${listId}-${active}`)?.scrollIntoView?.({ block: "nearest" });
  }, [active, listId]);

  const pick = (index: number) => {
    setActive(null);
    button.current?.focus({ preventScroll: true });
    if (options[index] && options[index].value !== value) onChange(options[index].value);
  };
  const find = (key: string, now: number) => {
    const text = (now - typed.current.at > TYPING_PAUSE_MS ? "" : typed.current.text) + key.toLowerCase();
    typed.current = { text, at: now };
    const repeated = [...text].every((letter) => letter === text[0]);
    const wanted = repeated ? text[0] : text;
    const from = (active ?? chosen) + (repeated ? 1 : 0);
    for (let step = 0; step < options.length; step += 1) {
      const index = (Math.max(from, 0) + step) % options.length;
      if (options[index].label.toLowerCase().startsWith(wanted)) return setActive(index);
    }
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.ctrlKey || event.metaKey) return;
    const typing = event.key === " " && event.timeStamp - typed.current.at < TYPING_PAUSE_MS && typed.current.text !== "";
    if (event.key === "Escape") {
      if (!open) return;
      event.stopPropagation();
      setActive(null);
    } else if (event.key === "Tab") {
      setActive(null);
      return;
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      const step = event.key === "ArrowDown" ? 1 : -1;
      setActive(active === null ? Math.max(chosen, 0) : Math.max(0, Math.min(options.length - 1, active + step)));
    } else if (event.key === "Home") setActive(0);
    else if (event.key === "End") setActive(options.length - 1);
    else if (event.key === "Enter" || (event.key === " " && !typing)) {
      if (active === null) setActive(Math.max(chosen, 0));
      else pick(active);
    } else if (event.key.length === 1 && !event.altKey) find(event.key, event.timeStamp);
    else return;
    event.preventDefault();
  };

  return (
    <>
      <button ref={button} id={id} type="button" role="combobox" className={`dropdown ${className}`.trim()} disabled={disabled}
        aria-label={label} aria-haspopup="listbox" aria-expanded={open} aria-controls={open ? listId : undefined}
        aria-activedescendant={open ? `${listId}-${active}` : undefined}
        onMouseDown={(event) => event.preventDefault()} onClick={() => {
          button.current?.focus({ preventScroll: true });
          setActive(open ? null : Math.max(chosen, 0));
        }} onKeyDown={onKeyDown} onBlur={() => setActive(null)}>
        {current?.mark}<span>{current?.label}</span><Icon name="down" />
      </button>
      {open && createPortal(
        <div ref={list} id={listId} role="listbox" aria-label={label ?? "Choices"} className="dropdown-list" style={place}
          onMouseDown={(event) => event.preventDefault()}>
          {options.map((option, index) => (
            <div key={option.value} id={`${listId}-${index}`} role="option" aria-selected={index === chosen}
              className={index === active ? "active" : undefined} onMouseMove={() => { if (active !== index) setActive(index); }} onClick={() => pick(index)}>
              <Icon name="check" />{option.mark}<span>{option.label}</span>{option.detail && <small>{option.detail}</small>}
            </div>
          ))}
        </div>, document.body)}
    </>
  );
}
