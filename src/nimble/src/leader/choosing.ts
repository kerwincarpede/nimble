import { useLayoutEffect, useSyncExternalStore } from "react";

let open = 0;
const listeners = new Set<() => void>();

function count(change: number) {
  open += change;
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useChoosing(choosing: boolean) {
  useLayoutEffect(() => {
    if (!choosing) return;
    count(1);
    return () => count(-1);
  }, [choosing]);
}

export function useChoiceOpen(): boolean {
  return useSyncExternalStore(subscribe, () => open > 0);
}
