import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Icon } from "./icons";
import { controlInUse, focusQuietly } from "./lastPress";
import NimbleLogo from "./NimbleLogo";
import { ToastArea } from "./toasts";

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
  page?: "titled" | "plain";
  label?: string;
  unfinished?: boolean;
  onKeyDown?: (event: KeyboardEvent) => void;
}

const FOCUSABLE = 'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), summary, [tabindex]:not([tabindex="-1"]):not([disabled])';

function reachable(element: HTMLElement): boolean {
  if (element.closest("[hidden]") || element.getAttribute("tabindex") === "-1") return false;
  if (element.matches("summary") && !element.parentElement?.matches("details")) return false;
  const closed = element.parentElement?.closest("details:not([open])");
  if (!closed) return true;
  return element.matches("summary") && element.parentElement === closed && !closed.parentElement?.closest("details:not([open])");
}

const SCROLLS = ".dlg-body, .upd-changes";

function markScrolling(panel: HTMLElement, name: string) {
  for (const area of panel.querySelectorAll<HTMLElement>(SCROLLS)) {
    if (area.scrollHeight > area.clientHeight + 1) {
      if (area.dataset.scrollStop) continue;
      area.dataset.scrollStop = "true";
      area.tabIndex = 0;
      if (!area.hasAttribute("role")) area.setAttribute("role", "group");
      if (!area.hasAttribute("aria-label") && !area.hasAttribute("aria-labelledby")) area.setAttribute("aria-labelledby", name);
    } else if (area.dataset.scrollStop && area !== document.activeElement) {
      delete area.dataset.scrollStop;
      area.removeAttribute("tabindex");
    }
  }
}

function underneath(own: HTMLElement | null): HTMLElement | null {
  const below = [...document.querySelectorAll<HTMLElement>('[role="dialog"][aria-modal="true"]')].filter((dialog) => dialog !== own).pop();
  return below ? [...below.querySelectorAll<HTMLElement>(FOCUSABLE)].find(reachable) ?? below : null;
}

export default function Dialog({ title, eyebrow, onClose, children, footer, className = "", below, top, scrimCloses = true, headerActions, page, label, unfinished, onKeyDown: handleKey }: Props) {
  const panel = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const [before] = useState(controlInUse);
  const close = useRef(onClose);
  useEffect(() => {
    close.current = onClose;
  });

  useEffect(() => {
    const first = panel.current?.querySelector<HTMLElement>("[autofocus], [data-autofocus]") ?? [...(panel.current?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? [])].find(reachable);
    (first ?? panel.current)?.focus();
    const own = panel.current;
    return () => focusQuietly(before?.isConnected && !before.matches(":disabled") ? before : underneath(own) ?? document.querySelector<HTMLElement>("main h1[tabindex]"));
  }, [before]);

  useEffect(() => {
    const own = panel.current;
    if (!own) return;
    let frame = 0;
    const bringBack = () => {
      if (document.activeElement !== document.body) return;
      const open = document.querySelectorAll('[role="dialog"][aria-modal="true"]');
      if (open[open.length - 1] === own) own.focus();
    };
    const watcher = new MutationObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => { frame = requestAnimationFrame(bringBack); });
    });
    watcher.observe(own, { childList: true, subtree: true, attributes: true, attributeFilter: ["disabled"] });
    return () => {
      watcher.disconnect();
      cancelAnimationFrame(frame);
    };
  }, []);

  useEffect(() => {
    const own = panel.current;
    if (!own) return;
    let frame = 0;
    const mark = () => markScrolling(own, titleId);
    const later = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(mark);
    };
    mark();
    const content = new MutationObserver(later);
    content.observe(own, { childList: true, subtree: true, characterData: true });
    window.addEventListener("resize", later);
    return () => {
      content.disconnect();
      window.removeEventListener("resize", later);
      cancelAnimationFrame(frame);
    };
  }, [titleId]);

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Tab" && panel.current) markScrolling(panel.current, titleId);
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
    <div className={`dlg-layer${top ? " top" : ""}${page ? " page" : ""}`} onKeyDown={onKeyDown}>
      <div className="dlg-scrim" data-testid="scrim" onClick={() => {
        if (scrimCloses) close.current();
      }} />
      <div ref={panel} className={`dlg ${className}`.trim()} role="dialog" aria-modal="true" aria-label={label} aria-labelledby={label ? undefined : titleId} data-unfinished={unfinished || undefined} tabIndex={-1}>
        {page === "plain" ? <h2 id={titleId} className="visually-hidden">{title}</h2> : page ? <header className="page-head">
          <NimbleLogo size={18} />
          <span aria-hidden="true">/</span>
          <h2 id={titleId}>{title}</h2>
          {headerActions}
        </header> : <header className="dlg-head">
          <div>
            {eyebrow && <p className="eyebrow">{eyebrow}</p>}
            <h2 id={titleId}>{title}</h2>
          </div>
          {headerActions}
          <button type="button" tabIndex={0} className="icon-btn" aria-label="Close" onClick={() => close.current()}>
            <Icon name="x" />
          </button>
        </header>}
        {below}
        {children}
        {footer && <footer className="dlg-foot">{footer}</footer>}
        <ToastArea />
      </div>
    </div>
  );
}
