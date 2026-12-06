import { useCallback, useSyncExternalStore, type RefObject } from "react";
import type { AppId } from "../runtime/types";
import { workspace } from "./api";

const BATCH = 12;

const icons = new Map<string, string | null>();
const waiting = new Map<string, { app: AppId; listeners: Set<() => void> }>();
let loading = false;

export function forgetAppIcons(): void {
  icons.clear();
  waiting.clear();
}

async function load() {
  if (loading) return;
  loading = true;
  await Promise.resolve();
  while (waiting.size) {
    const batch = [...waiting].slice(0, BATCH);
    const found = await workspace({ kind: "appIcons", apps: batch.map(([, { app }]) => app) }).catch(() => []);
    batch.forEach(([key, { listeners }], index) => {
      const icon = found?.[index];
      icons.set(key, typeof icon === "string" && icon.startsWith("data:image/") ? icon : null);
      waiting.delete(key);
      listeners.forEach((listener) => listener());
    });
  }
  loading = false;
}

function request(key: string, listener: () => void): () => void {
  const entry = waiting.get(key) ?? { app: JSON.parse(key) as AppId, listeners: new Set<() => void>() };
  entry.listeners.add(listener);
  waiting.set(key, entry);
  void load();
  return () => {
    entry.listeners.delete(listener);
  };
}

function watch(key: string, element: HTMLElement | null, changed: () => void): () => void {
  if (icons.get(key)) return () => {};
  if (typeof IntersectionObserver === "undefined" || !element) return request(key, changed);
  let stop = () => {};
  const observer = new IntersectionObserver((entries) => {
    if (!entries.some(({ isIntersecting }) => isIntersecting)) return;
    observer.disconnect();
    if (icons.get(key)) changed();
    else stop = request(key, changed);
  }, { rootMargin: "120px" });
  observer.observe(element);
  return () => {
    observer.disconnect();
    stop();
  };
}

export function useAppIcon(app: AppId | undefined, element: RefObject<HTMLElement | null>): string | null {
  const key = app ? JSON.stringify(app) : null;
  const subscribe = useCallback((changed: () => void) => key ? watch(key, element.current, changed) : () => {}, [key, element]);
  return useSyncExternalStore(subscribe, () => (key && icons.get(key)) || null);
}
