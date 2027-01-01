import { useSyncExternalStore } from "react";
import { shortcutKey } from "./menuKeys";
import type { MenuItem } from "./types";

let copied: MenuItem | null = null;
const listeners = new Set<() => void>();

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

function copy(item: MenuItem | null) {
  copied = item;
  listeners.forEach((listener) => listener());
}

export function useKeyClipboard(): [MenuItem | null, (item: MenuItem | null) => void] {
  return [useSyncExternalStore(subscribe, () => copied), copy];
}

export function typingAt(target: EventTarget | null): boolean {
  const element = target instanceof Element ? target : null;
  return !!element?.closest("input, textarea, select, [contenteditable=''], [contenteditable='true'], .dlg, .kc.lg, .kc.xl");
}

export function clipboardCommand(event: Pick<KeyboardEvent, "key" | "metaKey" | "ctrlKey" | "altKey" | "shiftKey"> & { code?: string }, mac: boolean): "copy" | "cut" | "paste" | null {
  const modifier = mac ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;
  if (!modifier || event.altKey || event.shiftKey) return null;
  switch (shortcutKey(event)) {
    case "c":
      return "copy";
    case "x":
      return "cut";
    case "v":
      return "paste";
    default:
      return null;
  }
}
