import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Icon } from "./icons";

interface Props {
  title: ReactNode;
  eyebrow?: ReactNode;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
  className?: string;
  below?: ReactNode;
  top?: boolean;
  scrimCloses?: boolean;
  headerActions?: ReactNode;
  onKeyDown?: (event: KeyboardEvent) => void;
}

const FOCUSABLE = 'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), summary, [tabindex]:not([tabindex="-1"])';

function reachable(element: HTMLElement): boolean {
  if (element.closest("[hidden]")) return false;
  if (element.matches("summary") && !element.parentElement?.matches("details")) return false;
  const closed = element.parentElement?.closest("details:not([open])");
  if (!closed) return true;
  return element.matches("summary") && element.parentElement === closed && !closed.parentElement?.closest("details:not([open])");
}

function underneath(own: HTMLElement | null): HTMLElement | null {
  const below = [...document.querySelectorAll<HTMLElement>('[role="dialog"][aria-modal="true"]')].filter((dialog) => dialog !== own).pop();
  return below ? [...below.querySelectorAll<HTMLElement>(FOCUSABLE)].find(reachable) ?? below : null;
}

export default function Dialog({ title, eyebrow, onClose, children, footer, className = "", below, top, scrimCloses = true, headerActions, onKeyDown: handleKey }: Props) {
  const panel = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const [before] = useState(() => document.activeElement as HTMLElement | null);
  const close = useRef(onClose);
  useEffect(() => {
    close.current = onClose;
  });

  useEffect(() => {
    const first = panel.current?.querySelector<HTMLElement>("[autofocus], [data-autofocus]") ?? [...(panel.current?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? [])].find(reachable);
    (first ?? panel.current)?.focus();
    const own = panel.current;
    return () => (before?.isConnected ? before : underneath(own) ?? document.querySelector<HTMLElement>("main h1[tabindex]"))?.focus?.();
  }, [before]);

  const onKeyDown = (event: KeyboardEvent) => {
    handleKey?.(event);
    if (event.defaultPrevented) return;
    if (event.key === "Escape") {
      event.stopPropagation();
      close.current();
      return;
    }
    if (event.key !== "Tab" || !panel.current) return;
    const items = [...panel.current.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(reachable);
    if (!items.length) return;
    const first = items[0];
    const last = items[items.length - 1];
    const inside = items.includes(document.activeElement as HTMLElement);
    if (event.shiftKey && (document.activeElement === first || !inside)) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && (document.activeElement === last || !inside)) {
      event.preventDefault();
      first.focus();
    }
  };

  return (
    <div className={`dlg-layer${top ? " top" : ""}`} onKeyDown={onKeyDown}>
      <div className="dlg-scrim" data-testid="scrim" onClick={() => {
        if (scrimCloses) close.current();
      }} />
      <div ref={panel} className={`dlg ${className}`.trim()} role="dialog" aria-modal="true" aria-labelledby={titleId} tabIndex={-1}>
        <header className="dlg-head">
          <div>
            {eyebrow && <p className="eyebrow">{eyebrow}</p>}
            <h2 id={titleId}>{title}</h2>
          </div>
          {headerActions}
          <button type="button" className="icon-btn" aria-label="Close" onClick={() => close.current()}>
            <Icon name="x" />
          </button>
        </header>
        {below}
        {children}
        {footer && <footer className="dlg-foot">{footer}</footer>}
      </div>
    </div>
  );
}
