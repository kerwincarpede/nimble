import { useEffect, useRef, type FocusEvent } from "react";

export function useKeptFocus(busy: boolean) {
  const last = useRef<HTMLElement | null>(null);
  useEffect(() => {
    const control = last.current;
    if (busy || !control || document.activeElement !== document.body) return;
    if (control.isConnected && !control.matches(":disabled")) control.focus({ preventScroll: true });
  }, [busy]);
  return {
    onPointerDownCapture: () => { last.current = null; },
    onFocusCapture: (event: FocusEvent<HTMLElement>) => { last.current = event.target; },
  };
}
