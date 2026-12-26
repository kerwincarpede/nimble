import { useEffect, useRef, type FocusEvent } from "react";

export function useKeptFocus(busy: boolean, instead?: () => HTMLElement | null | undefined) {
  const last = useRef<HTMLElement | null>(null);
  const fallback = useRef(instead);
  useEffect(() => { fallback.current = instead; });
  useEffect(() => {
    const control = last.current;
    if (busy || !control || document.activeElement !== document.body) return;
    const next = control.isConnected ? control : fallback.current?.();
    if (next && !next.matches(":disabled")) next.focus({ preventScroll: true });
  }, [busy]);
  return {
    onPointerDownCapture: () => { last.current = null; },
    onFocusCapture: (event: FocusEvent<HTMLElement>) => { last.current = event.target; },
  };
}
