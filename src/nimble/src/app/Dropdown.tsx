import { useEffect, useId, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Icon } from "./icons";
import "./dropdown.css";

export interface DropdownOption {
  value: string;
  label: string;
  detail?: string;
  mark?: ReactNode;
  group?: string;
  disabled?: boolean;
}

const TYPING_PAUSE_MS = 700;
const EDGE = 8;
const WIDEST = 440;

function nextEnabled(options: DropdownOption[], from: number, step: 1 | -1): number {
  for (let index = from; index >= 0 && index < options.length; index += step) {
    if (!options[index].disabled) return index;
  }
  return -1;
}

export default function Dropdown({ id, label, value, options, onChange, className = "", disabled, placeholder, describedBy, invalid, autoFocus }: {
  id?: string;
  label?: string;
  value: string;
  options: DropdownOption[];
  onChange: (value: string) => void;
  className?: string;
  disabled?: boolean;
  placeholder?: string;
  describedBy?: string;
  invalid?: boolean;
  autoFocus?: boolean;
}) {
  const listId = useId();
  const [active, setActive] = useState<number | null>(null);
  const [place, setPlace] = useState<CSSProperties>({});
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const typed = useRef({ text: "", at: 0 });
  const chosen = options.findIndex((option) => option.value === value);
  const current = options[chosen];
  const first = Math.max(nextEnabled(options, 0, 1), 0);
  const start = chosen >= 0 && !options[chosen].disabled ? chosen : first;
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
      maxHeight: Math.min(360, (up ? above : below) - 4),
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
    if (options[index]?.disabled) return;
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
      if (!options[index].disabled && options[index].label.toLowerCase().startsWith(wanted)) return setActive(index);
    }
  };
  const move = (step: 1 | -1) => {
    if (active === null) return setActive(start);
    const next = nextEnabled(options, active + step, step);
    if (next >= 0) setActive(next);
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
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") move(event.key === "ArrowDown" ? 1 : -1);
    else if (event.key === "Home") setActive(first);
    else if (event.key === "End") setActive(Math.max(nextEnabled(options, options.length - 1, -1), 0));
    else if (event.key === "Enter" || (event.key === " " && !typing)) {
      if (active === null) setActive(start);
      else pick(active);
    } else if (event.key.length === 1 && !event.altKey) find(event.key, event.timeStamp);
    else return;
    event.preventDefault();
  };

  return (
    <>
      <button ref={button} id={id} type="button" role="combobox" className={`dropdown ${className}`.trim()} disabled={disabled}
        aria-label={label} aria-haspopup="listbox" aria-expanded={open} aria-controls={open ? listId : undefined}
        aria-activedescendant={open ? `${listId}-${active}` : undefined} aria-describedby={describedBy} aria-invalid={invalid || undefined}
        autoFocus={autoFocus} data-autofocus={autoFocus || undefined}
        onMouseDown={(event) => event.preventDefault()} onClick={() => {
          button.current?.focus({ preventScroll: true });
          setActive(open ? null : start);
        }} onKeyDown={onKeyDown} onBlur={() => setActive(null)}>
        {current?.mark}
        <span className={current ? undefined : "placeholder"}>{current?.label ?? placeholder}</span>
        {current?.detail && <small>{current.detail}</small>}
        <Icon name="down" />
      </button>
      {open && createPortal(
        <div ref={list} id={listId} role="listbox" aria-label={label ?? "Choices"} className="dropdown-list" style={place}
          onMouseDown={(event) => event.preventDefault()}>
          {options.map((option, index) => (
            <OptionRow key={option.value} id={`${listId}-${index}`} option={option} heading={option.group !== undefined && option.group !== options[index - 1]?.group ? option.group : undefined}
              selected={index === chosen} active={index === active} onHover={() => { if (active !== index && !option.disabled) setActive(index); }} onPick={() => pick(index)} />
          ))}
        </div>, document.body)}
    </>
  );
}

function OptionRow({ id, option, heading, selected, active, onHover, onPick }: {
  id: string;
  option: DropdownOption;
  heading?: string;
  selected: boolean;
  active: boolean;
  onHover: () => void;
  onPick: () => void;
}) {
  return (
    <>
      {heading !== undefined && <div role="presentation" className="dropdown-group">{heading}</div>}
      <div id={id} role="option" aria-selected={selected} aria-disabled={option.disabled || undefined} aria-label={option.detail ? `${option.label}, ${option.detail}` : undefined}
        className={active ? "active" : undefined} onMouseMove={onHover} onClick={onPick}>
        <Icon name="check" />{option.mark}<span>{option.label}</span>{option.detail && <small>{option.detail}</small>}
      </div>
    </>
  );
}
