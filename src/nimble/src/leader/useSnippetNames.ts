import { listen } from "@tauri-apps/api/event";
import { useEffect, useSyncExternalStore } from "react";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import { snippets } from "../snippets/api";

let names: ReadonlySet<string> | null = null;
let current = false;
let asked = 0;
let watching = false;
const listeners = new Set<() => void>();

function load() {
  const mine = ++asked;
  const settle = (next: ReadonlySet<string> | null) => {
    if (mine !== asked) return;
    names = next;
    current = watching && !!next;
    for (const listener of listeners) listener();
  };
  snippets({ kind: "load" })
    .then(({ snippets: saved }) => settle(new Set(saved.map(({ name }) => name))))
    .catch(() => settle(null));
}

function changed() {
  current = false;
  asked += 1;
  if (listeners.size) load();
}

function watch() {
  if (watching) return;
  watching = true;
  listen(CONFIG_CHANGED_EVENT, changed).catch(() => { watching = current = false; });
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

const idle = () => () => {};

export function forgetSnippetNames(): void {
  names = null;
  current = watching = false;
  asked += 1;
}

export function useSnippetNames(wanted: boolean): ReadonlySet<string> | null {
  useEffect(() => {
    if (!wanted) return;
    watch();
    if (!current) load();
  }, [wanted]);
  return useSyncExternalStore(wanted ? subscribe : idle, () => (wanted ? names : null));
}
