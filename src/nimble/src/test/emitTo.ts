import { emit, type EventTarget } from "@tauri-apps/api/event";

interface Listened {
  event: string;
  target: EventTarget;
}

interface Internals {
  invoke: (cmd: string, args?: unknown, options?: unknown) => Promise<unknown>;
}

let listened: Listened[] = [];

export function watchListeners() {
  listened = [];
  const internals = (window as unknown as { __TAURI_INTERNALS__: Internals }).__TAURI_INTERNALS__;
  const { invoke } = internals;
  internals.invoke = (cmd, args, options) => {
    if (cmd === "plugin:event|listen") listened.push(args as Listened);
    return invoke(cmd, args, options);
  };
}

function hears({ target }: Listened, label: string): boolean {
  return target.kind === "Any" || (target.kind !== "App" && target.label === label);
}

export async function emitTo(label: string, event: string, payload?: unknown) {
  const listeners = listened.filter((entry) => entry.event === event);
  if (!listeners.length || !listeners.every((entry) => hears(entry, label))) throw new Error(`The ${label} window doesn't listen for ${event}`);
  await emit(event, payload);
}
