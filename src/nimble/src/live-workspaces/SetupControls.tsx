import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import type { WorkspaceSnapshot } from "./api";
import type { TilingSettings } from "./tiling";

export const SAVE_AFTER_MS = 600;

export function NumberField({ label, accessibleName, value, placeholder, onCommit, disabled, optional = false, unit = "pt", hideLabel = false, bold = false, max = 5000, clamp }: {
  label: string;
  accessibleName?: string;
  value: number | undefined;
  placeholder?: number;
  onCommit: (value: number | null) => void;
  disabled?: boolean;
  optional?: boolean;
  unit?: string;
  hideLabel?: boolean;
  bold?: boolean;
  max?: number;
  clamp?: { min: number; max: number };
}) {
  const shown = value === undefined ? "" : String(value);
  const [draft, setDraft] = useState(shown);
  const [base, setBase] = useState(shown);
  const [invalid, setInvalid] = useState(false);
  const [editing, setEditing] = useState(false);
  const sent = useRef<{ text: string; from: string } | null>(null);
  if (base !== shown) {
    setBase(shown);
    if (!editing || draft === base || (draft && Number(draft) === value)) {
      setDraft(shown);
      setInvalid(false);
    }
  }
  const id = useId();
  const errorId = `${id}-error`;
  const timer = useRef<number | undefined>(undefined);
  const latest = useRef({ shown, onCommit });
  useEffect(() => {
    latest.current = { shown, onCommit };
  });
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const commit = (input: HTMLInputElement, quietly = false) => {
    window.clearTimeout(timer.current);
    let text = input.value.trim();
    let number = text ? Number(text) : null;
    if (input.validity.badInput || (number === null ? !optional : !Number.isInteger(number) || number < 0 || number > max)) {
      if (!quietly) setInvalid(true);
      return;
    }
    if (clamp && number !== null && (number < clamp.min || number > clamp.max)) {
      if (quietly) return;
      number = Math.min(clamp.max, Math.max(clamp.min, number));
      text = String(number);
      setDraft(text);
    }
    setInvalid(false);
    const from = latest.current.shown;
    if (text === from || (sent.current?.text === text && sent.current.from === from)) return;
    sent.current = { text, from };
    latest.current.onCommit(number);
  };
  return (
    <span className={`ws-number${bold ? " own" : ""}`}>
      <label htmlFor={id} className={hideLabel ? "ws-hidden" : undefined}>{label}</label>
      <input id={id} aria-label={accessibleName} type="number" inputMode="numeric" min={0} max={max} step={1} value={draft} disabled={disabled}
        placeholder={placeholder === undefined ? undefined : String(placeholder)}
        aria-invalid={invalid || undefined} aria-describedby={invalid ? errorId : undefined}
        onChange={(event) => {
          const input = event.currentTarget;
          sent.current = null;
          setDraft(input.value);
          setEditing(true);
          setInvalid(false);
          window.clearTimeout(timer.current);
          timer.current = window.setTimeout(() => commit(input, true), SAVE_AFTER_MS);
        }}
        onBlur={(event) => {
          setEditing(false);
          commit(event.currentTarget);
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            sent.current = null;
            commit(event.currentTarget);
          }
          if (event.key === "Escape" && (draft !== shown || invalid)) {
            event.stopPropagation();
            window.clearTimeout(timer.current);
            setDraft(shown);
            setInvalid(false);
          }
        }} />
      {unit && <span className="ws-unit" aria-hidden="true">{unit}</span>}
      {invalid && <small className="ws-number-error" id={errorId} role="alert">Enter a whole number from 0 to {max}.</small>}
    </span>
  );
}

export interface SetupProps {
  snapshot: WorkspaceSnapshot;
  saveStatus: ReactNode;
  disabled: boolean;
  saveError?: string | null;
  save: (update: (current: TilingSettings, snapshot: WorkspaceSnapshot) => TilingSettings, options?: { checkLeaderRevision?: true; undo?: true }) => Promise<boolean>;
}
