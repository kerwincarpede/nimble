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

const FOCUSABLE = 'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

export default function Dialog({ title, eyebrow, onClose, children, footer, className = "", below, top, scrimCloses = true, headerActions, onKeyDown: handleKey }: Props) {
  const panel = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const [before] = useState(() => document.activeElement as HTMLElement | null);
  const close = useRef(onClose);
  useEffect(() => {
    close.current = onClose;
  });

  useEffect(() => {
    const first = panel.current?.querySelector<HTMLElement>("[autofocus], [data-autofocus]") ?? panel.current?.querySelector<HTMLElement>(FOCUSABLE);
    (first ?? panel.current)?.focus();
    return () => (before?.isConnected ? before : document.querySelector<HTMLElement>("main h1[tabindex]"))?.focus?.();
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
    const items = [...panel.current.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => !el.closest("[hidden]"));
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
