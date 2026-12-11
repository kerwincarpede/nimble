import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Icon } from "./icons";
import { ToastContext, type ToastAction, type ToastKind } from "./toast";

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
    setToasts((current) => [...current, { id, text, kind, action }].slice(-3));
    run(id, action || kind === "warn" ? LONG_MS : SHORT_MS);
  }, [run]);
  const value = useMemo(() => show, [show]);
  return (
    <ToastContext.Provider value={value}>
      {children}
      <div className="toasts" role="status" aria-live="polite">
        {toasts.map((toast) => (
          <div key={toast.id} className="toast" role={toast.kind === "warn" ? "alert" : undefined}
            onPointerEnter={() => hold(toast.id)} onPointerLeave={() => resume(toast.id)}>
            <i className={toast.kind} />
            <span>{toast.text}</span>
            {toast.action && <button type="button" onClick={() => {
              dismiss(toast.id);
              toast.action?.run();
            }}>{toast.action.label}</button>}
            {(toast.action || toast.kind === "warn") && (
              <button type="button" className="toast-x" aria-label="Dismiss" onClick={() => dismiss(toast.id)}>
                <Icon name="x" />
              </button>
            )}
          </div>
        ))}
      </div>
    </ToastContext.Provider>
  );
}
