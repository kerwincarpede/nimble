import { useCallback, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Icon } from "./icons";
import { ToastContext, ToastPlacesContext, type ToastAction, type ToastKind } from "./toast";

const SHORT_MS = 3200;
const LONG_MS = 8000;

interface Toast {
  id: number;
  text: string;
  kind: ToastKind;
  action?: ToastAction;
}

interface Clock {
  timer: ReturnType<typeof setTimeout> | null;
  due: number;
  left: number;
}

const inDialog = (place: HTMLElement) => Number(!!place.closest('[role="dialog"]'));
const inOrder = (a: HTMLElement, b: HTMLElement) =>
  inDialog(a) - inDialog(b) || (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1);

export function ToastArea() {
  const places = useContext(ToastPlacesContext);
  const area = useRef<HTMLDivElement>(null);
  const [own, setOwn] = useState<HTMLElement | null>(null);
  const claim = places?.claim;
  useLayoutEffect(() => {
    if (!claim || !area.current) return;
    setOwn(area.current);
    return claim(area.current);
  }, [claim]);
  return places && <div ref={area} className="toasts" role="status" aria-live="polite">{own && places.place === own ? places.shown : null}</div>;
}

export function ToastProvider({ children }: { children: ReactNode }) {
  const [toasts, setToasts] = useState<Toast[]>([]);
  const next = useRef(0);
  const clocks = useRef(new Map<number, Clock>());
  useEffect(() => {
    const pending = clocks.current;
    return () => pending.forEach(({ timer }) => timer && clearTimeout(timer));
  }, []);
  const dismiss = useCallback((id: number) => {
    const clock = clocks.current.get(id);
    if (clock?.timer) clearTimeout(clock.timer);
    clocks.current.delete(id);
    setToasts((current) => current.filter((toast) => toast.id !== id));
  }, []);
  const run = useCallback((id: number, left: number) => {
    const clock: Clock = { timer: null, due: Date.now() + left, left };
    clock.timer = setTimeout(() => dismiss(id), left);
    clocks.current.set(id, clock);
  }, [dismiss]);
  const hold = useCallback((id: number) => {
    const clock = clocks.current.get(id);
    if (!clock?.timer) return;
    clearTimeout(clock.timer);
    clocks.current.set(id, { timer: null, due: clock.due, left: Math.max(clock.due - Date.now(), 0) });
  }, []);
  const resume = useCallback((id: number) => {
    const clock = clocks.current.get(id);
    if (clock && !clock.timer) run(id, clock.left);
  }, [run]);
  const show = useCallback((text: string, kind: ToastKind = "ok", action?: ToastAction) => {
    next.current += 1;
    const id = next.current;
    setToasts((current) => [...current.filter((toast) => toast.text !== text || !!toast.action), { id, text, kind, action }].slice(-3));
    run(id, action || kind === "warn" ? LONG_MS : SHORT_MS);
  }, [run]);
  const value = useMemo(() => show, [show]);
  const [places, setPlaces] = useState<HTMLElement[]>([]);
  const claim = useCallback((place: HTMLElement) => {
    setPlaces((current) => [...current, place].sort(inOrder));
    return () => setPlaces((current) => current.filter((each) => each !== place));
  }, []);
  const place = places[places.length - 1] ?? null;
  useEffect(() => {
    [...clocks.current.keys()].forEach(resume);
  }, [place, resume]);
  const cameFrom = useRef<HTMLElement | null>(null);
  const close = (id: number, from: HTMLElement) => {
    const leaving = from.contains(document.activeElement);
    dismiss(id);
    if (leaving && cameFrom.current?.isConnected) cameFrom.current.focus({ preventScroll: true });
  };
  const shown = toasts.map((toast) => (
    <div key={toast.id} className="toast" role={toast.kind === "warn" ? "alert" : undefined}
      onPointerEnter={() => hold(toast.id)}
      onPointerLeave={(event) => {
        if (!event.currentTarget.contains(document.activeElement)) resume(toast.id);
      }}
      onFocus={(event) => {
        hold(toast.id);
        const from = event.relatedTarget;
        if (!(from instanceof HTMLElement)) cameFrom.current = null;
        else if (!from.closest(".toasts")) cameFrom.current = from;
      }}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget) && !event.currentTarget.matches(":hover")) resume(toast.id);
      }}>
      <i className={toast.kind} />
      <span>{toast.text}</span>
      {toast.action && <button type="button" onClick={(event) => {
        close(toast.id, event.currentTarget);
        toast.action?.run();
      }}>{toast.action.label}</button>}
      {(toast.action || toast.kind === "warn") && (
        <button type="button" className="toast-x" aria-label="Dismiss" onClick={(event) => close(toast.id, event.currentTarget)}>
          <Icon name="x" />
        </button>
      )}
    </div>
  ));
  return (
    <ToastContext.Provider value={value}>
      <ToastPlacesContext.Provider value={{ shown, place, claim }}>
        {children}
        <ToastArea />
      </ToastPlacesContext.Provider>
    </ToastContext.Provider>
  );
}
