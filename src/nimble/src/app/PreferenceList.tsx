import { useEffect, useRef, type ReactNode } from "react";
import { Icon } from "./icons";
import "./preferenceList.css";

export interface PreferenceEntry {
  key: string;
  name: string;
  title?: string;
  detail?: string;
  last?: boolean;
}

export default function PreferenceList({ id, className, entries, empty, disabled, onReorder, onRemove, children }: {
  id: string;
  className: string;
  entries: PreferenceEntry[];
  empty: ReactNode;
  disabled?: boolean;
  onReorder: (from: number, to: number) => void;
  onRemove: (index: number) => void;
  children: ReactNode;
}) {
  const root = useRef<HTMLDivElement>(null);
  const waiting = useRef<{ row: number; actions: number[] } | null>(null);
  const placeFocus = () => {
    if (!waiting.current) return;
    const { row, actions } = waiting.current;
    const now = document.activeElement;
    waiting.current = null;
    if (now && now !== document.body && !root.current?.contains(now)) return;
    const buttons = [...root.current?.querySelectorAll(".display-preferences > li")[row]?.querySelectorAll<HTMLButtonElement>(".display-preference-actions button") ?? []];
    const target = actions.map((action) => buttons[action]).find((button) => button && !button.disabled);
    (target ?? root.current?.querySelector<HTMLElement>('[aria-label="Add preferred display"]'))?.focus({ preventScroll: true });
  };
  const focusRow = (row: number, ...actions: number[]) => { waiting.current = { row, actions }; };
  useEffect(() => { if (!disabled) placeFocus(); });
  const move = (from: number, to: number) => {
    focusRow(to, to < from ? 0 : 1, to < from ? 1 : 0);
    onReorder(from, to);
  };
  const remove = (row: number) => {
    focusRow(Math.min(row, entries.length - 2), 2);
    onRemove(row);
  };
  return (
    <div ref={root} className={className} role="group" aria-labelledby={`${id}-label`}>
      <span id={`${id}-label`} className="label">Preferred displays</span>
      {entries.length ? (
        <ol className="display-preferences">
          {entries.map(({ key, name, title, detail, last }, index) => (
            <li key={key}>
              <span title={title}>{name}</span>{detail && <>{" "}<small>{detail}</small></>}
              <div className="display-preference-actions">
                <button type="button" className="icon-btn" disabled={disabled || index === 0 || last} title="Move up" aria-label={`Move ${name} up`} onClick={() => move(index, index - 1)}><Icon name="up" /></button>
                <button type="button" className="icon-btn" disabled={disabled || index === entries.length - 1 || entries[index + 1].last} title="Move down" aria-label={`Move ${name} down`} onClick={() => move(index, index + 1)}><Icon name="down" /></button>
                <button type="button" className="icon-btn" disabled={disabled} title="Remove preferred display" aria-label={`Remove ${name}`} onClick={() => remove(index)}><Icon name="x" /></button>
              </div>
            </li>
          ))}
        </ol>
      ) : empty}
      {children}
    </div>
  );
}
