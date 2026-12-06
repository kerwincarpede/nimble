import { useCallback, useMemo, useRef, useState, type ReactNode } from "react";
import { ToastContext, type ToastAction, type ToastKind } from "./toast";

interface Toast {
  id: number;
  text: string;
  kind: ToastKind;
  action?: ToastAction;
}

export function ToastProvider({ children }: { children: ReactNode }) {
  const [toasts, setToasts] = useState<Toast[]>([]);
  const next = useRef(0);
  const show = useCallback((text: string, kind: ToastKind = "ok", action?: ToastAction) => {
    next.current += 1;
    const id = next.current;
    setToasts((current) => [...current, { id, text, kind, action }].slice(-3));
    setTimeout(() => setToasts((current) => current.filter((toast) => toast.id !== id)), action ? 8000 : 3200);
  }, []);
  const value = useMemo(() => show, [show]);
  return (
    <ToastContext.Provider value={value}>
      {children}
      <div className="toasts" role="status" aria-live="polite">
        {toasts.map((toast) => (
          <div key={toast.id} className="toast">
            <i className={toast.kind} />
            <span>{toast.text}</span>
            {toast.action && <button type="button" onClick={() => {
              setToasts((current) => current.filter(({ id }) => id !== toast.id));
              toast.action?.run();
            }}>{toast.action.label}</button>}
          </div>
        ))}
      </div>
    </ToastContext.Provider>
  );
}
