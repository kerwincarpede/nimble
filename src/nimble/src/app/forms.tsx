import { useRef, useState, type InputHTMLAttributes, type ReactNode } from "react";
import { Icon } from "./icons";

interface ConfirmBlockProps {
  children: ReactNode;
  confirmLabel: string;
  onConfirm: () => void;
  onKeep: () => void;
}

export function ConfirmBlock({ children, confirmLabel, onConfirm, onKeep }: ConfirmBlockProps) {
  return (
    <div className="confirm" role="alert" onKeyDown={(event) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      onKeep();
    }}>
      <p>{children}</p>
      <button type="button" className="btn sm danger" onClick={onConfirm}>{confirmLabel}</button>
      <button type="button" className="btn sm" autoFocus onClick={onKeep}>Keep</button>
    </div>
  );
}

interface InlineConfirmProps {
  action: string;
  confirmLabel: string;
  question?: string;
  onConfirm: () => void;
}

export function InlineConfirm({ action, confirmLabel, question, onConfirm }: InlineConfirmProps) {
  const [asking, setAsking] = useState(false);
  const backToAction = useRef(false);
  if (asking) return (
    <span className="row">
      {question && <span className="small">{question}</span>}
      <button type="button" className="btn sm danger" onClick={onConfirm}>{confirmLabel}</button>
      <button type="button" className="btn sm" autoFocus onClick={() => { backToAction.current = true; setAsking(false); }}>Keep</button>
    </span>
  );
  return (
    <button type="button" className="btn sm ghost danger" ref={(node) => {
      if (!node || !backToAction.current) return;
      backToAction.current = false;
      node.focus();
    }} onClick={() => setAsking(true)}><Icon name="trash" />{action}</button>
  );
}

interface NameFieldProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "id" | "type" | "aria-invalid" | "aria-describedby"> {
  id: string;
  label: string;
  problem: string | null;
  announce?: boolean;
}

export function NameField({ id, label, problem, announce = false, ...input }: NameFieldProps) {
  const problemId = `${id}-problem`;
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <input id={id} type="text" autoComplete="off" {...input} aria-invalid={!!problem} aria-describedby={problem ? problemId : undefined} />
      {problem && <p id={problemId} className="msg bad" role={announce ? "alert" : undefined}>{announce && <Icon name="warn" />}{problem}</p>}
    </div>
  );
}
