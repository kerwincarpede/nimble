import { useEffect, useId, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent } from "react";
import { createPortal } from "react-dom";
import { Icon } from "../app/icons";
import "../app/dropdown.css";
import { rowOptions, type ActionGroup, type ActionOption } from "./workspaceActions";

const EDGE = 8;

export default function ActionPicker({ id, value, label, groups, onChange }: {
  id?: string;
  value: string;
  label: string;
  groups: ActionGroup[];
  onChange: (value: string) => void;
}) {
  const ids = useId();
  const [shown, setShown] = useState<number | null>(null);
  const [place, setPlace] = useState<CSSProperties>({});
  const button = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const open = shown !== null;
  const chosen = groups.findIndex(({ rows }) => rows.some((row) => rowOptions(row).some((option) => option.value === value)));
  const group = shown === null ? undefined : groups[shown];

  useLayoutEffect(() => {
    if (!open || !button.current || !panel.current) return;
    const box = button.current.getBoundingClientRect();
    const { offsetWidth, offsetHeight } = panel.current;
    const below = window.innerHeight - box.bottom - EDGE;
    const top = below >= offsetHeight + 4 ? box.bottom + 4 : box.top - offsetHeight - 4;
    setPlace({
      left: Math.max(EDGE, Math.min(box.left, window.innerWidth - offsetWidth - EDGE)),
      top: Math.max(EDGE, Math.min(top, window.innerHeight - offsetHeight - EDGE)),
    });
    (panel.current.querySelector<HTMLElement>('[aria-pressed="true"]') ?? panel.current.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]'))?.focus({ preventScroll: true });
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const outside = (event: Event) => {
      if (event.target instanceof Node && (button.current?.contains(event.target) || panel.current?.contains(event.target))) return;
      setShown(null);
    };
    const resized = () => setShown(null);
    document.addEventListener("pointerdown", outside);
    document.addEventListener("scroll", outside, true);
    window.addEventListener("resize", resized);
    return () => {
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("scroll", outside, true);
      window.removeEventListener("resize", resized);
    };
  }, [open]);

  const close = () => {
    setShown(null);
    button.current?.focus({ preventScroll: true });
  };
  const pick = (next: string) => {
    close();
    if (next !== value) onChange(next);
  };
  const focusTab = (index: number) => {
    setShown(index);
    panel.current?.querySelectorAll<HTMLElement>('[role="tab"]')[index]?.focus();
  };
  const onKeyDown = (event: KeyboardEvent) => {
    event.stopPropagation();
    if (event.key === "Escape" || event.key === "Tab") {
      event.preventDefault();
      return close();
    }
    const step = { ArrowDown: [1, 0], ArrowUp: [-1, 0], ArrowRight: [0, 1], ArrowLeft: [0, -1] }[event.key];
    if (!step || shown === null) return;
    event.preventDefault();
    const at = event.target instanceof HTMLElement ? event.target.closest<HTMLElement>("[data-row]") : null;
    if (!at) {
      if (step[0]) focusTab((shown + step[0] + groups.length) % groups.length);
      else if (step[1] > 0) panel.current?.querySelector<HTMLElement>("[data-row]:not(:disabled)")?.focus();
      return;
    }
    const column = Number(at.dataset.column) + step[1];
    if (column < 0) return focusTab(shown);
    for (let row = Number(at.dataset.row) + step[0]; row >= 0 && row < (group?.rows.length ?? 0); row += step[0]) {
      const next = panel.current?.querySelector<HTMLButtonElement>(`[data-row="${row}"][data-column="${column}"]`);
      if (next && !next.disabled) return next.focus();
      if (!step[0]) return;
    }
  };
  const optionProps = (option: ActionOption, row: number, column: number) => ({
    type: "button" as const, tabIndex: -1, disabled: option.disabled, "data-row": row, "data-column": column,
    "aria-pressed": option.value === value, onClick: () => pick(option.value),
  });

  return (
    <>
      <button ref={button} id={id} type="button" className="dropdown" aria-haspopup="dialog" aria-expanded={open} onClick={() => setShown(open ? null : Math.max(chosen, 0))}>
        {groups[chosen] && <span className="action-icon"><Icon name={groups[chosen].icon} /></span>}<span>{label}</span><Icon name="down" />
      </button>
      {group && createPortal(
        <div ref={panel} className="action-pop" role="dialog" aria-label="Choose an action" style={place} onKeyDown={onKeyDown}>
          <div className="action-groups" role="tablist" aria-label="Action groups" aria-orientation="vertical">
            {groups.map(({ name, icon }, index) => (
              <button key={name} type="button" role="tab" id={`${ids}-${index}`} aria-selected={index === shown} aria-controls={`${ids}-panel`} tabIndex={index === shown ? 0 : -1} onClick={() => setShown(index)}>
                <Icon name={icon} /><span>{name}</span><Icon name="chev" />
              </button>
            ))}
          </div>
          <div className="action-list" role="tabpanel" id={`${ids}-panel`} aria-labelledby={`${ids}-${shown}`}>
            {group.rows.map((row, index) => "arrows" in row ? (
              <div key={row.label} className="action-row">
                <span>{row.label}<small>{row.hint}</small></span>
                <span className="action-arrows">
                  {row.arrows.map((option, column) => <button key={option.value} {...optionProps(option, index, column)} className="kc sm" aria-label={option.label} title={option.label}>{option.arrow}</button>)}
                </span>
              </div>
            ) : (
              <button key={row.value} {...optionProps(row, index, 0)} className="action-row">
                <span>{row.label}{row.hint && <small>{row.hint}</small>}</span><Icon name="check" />
              </button>
            ))}
          </div>
        </div>, document.body)}
    </>
  );
}
