import { useEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent } from "react";
import { holdsCommandModifier, recordedKey } from "../leader/triggers";
import { useHost } from "../app/platform";
import { liveWorkspaces } from "./api";
import { DEMO_NAMES, type DemoKind, type DemoWindow } from "./demo";
import { chordId } from "./keyBindings";
import type { BoundKey, StyleId } from "./keyStyles";

export interface DemoState {
  kind: DemoKind;
  order: DemoWindow[];
  focused: DemoWindow;
  workspace: number;
  snap: string;
  said: string;
  pressed: string | null;
}

const HOLD_KEYS_EVERY_MS = 10_000;
const ORDER: DemoWindow[] = ["notes", "terminal", "messages"];
const CYCLE = ["tiles", "accordion", "scrolling"] as const;

export function demoKind(style: StyleId): DemoKind {
  return style === "snap" ? "snap" : style === "none" ? "free" : style === "scrolling" ? "scrolling" : "tiles";
}

export function startDemo(style: StyleId): DemoState {
  return { kind: demoKind(style), order: ORDER, focused: style === "scrolling" ? "terminal" : "notes", workspace: 0, snap: "snap left", said: "", pressed: null };
}

function toward(state: DemoState, direction: string): DemoWindow {
  const at = state.order.indexOf(state.focused);
  if (state.kind !== "tiles") {
    const step = direction === "left" || direction === "up" ? -1 : 1;
    return state.order[(at + step + state.order.length) % state.order.length];
  }
  if (direction === "left") return state.order[0];
  if (direction === "right") return at === 0 ? state.order[1] : state.focused;
  if (direction === "up") return at === 2 ? state.order[1] : state.focused;
  return at === 1 ? state.order[2] : at === 0 ? state.order[2] : state.focused;
}

function swapped(order: DemoWindow[], a: DemoWindow, b: DemoWindow): DemoWindow[] {
  return order.map((name) => (name === a ? b : name === b ? a : name));
}

export function runDemo(state: DemoState, key: BoundKey, workspaces: string[]): DemoState {
  const next = (change: Partial<DemoState>, said: string): DemoState => ({ ...state, ...change, said, pressed: key.chord });
  const [verb, direction] = key.command.split(" ");
  if (verb === "focus" || key.command === "next" || key.command === "previous") {
    const at = state.order.indexOf(state.focused);
    const focused = verb === "focus" ? toward(state, direction)
      : state.order[(at + (key.command === "next" ? 1 : state.order.length - 1)) % state.order.length];
    return next({ focused }, `${DEMO_NAMES[focused]} has focus.`);
  }
  if (verb === "move") {
    const other = toward(state, direction);
    return other === state.focused ? next({}, `${DEMO_NAMES[state.focused]} is already there.`)
      : next({ order: swapped(state.order, state.focused, other) }, `${DEMO_NAMES[state.focused]} moved ${direction}.`);
  }
  if (verb === "snap") return next({ snap: key.command, kind: "snap" }, `${key.label}.`);
  if (key.command === "toggle-layout" || key.command === "cycle-layout" || verb === "layout") {
    const kind = verb === "layout" ? direction as DemoKind
      : key.command === "toggle-layout" ? (state.kind === "accordion" ? "tiles" : "accordion")
        : CYCLE[(CYCLE.indexOf(state.kind as typeof CYCLE[number]) + 1) % CYCLE.length];
    return next({ kind }, `${{ tiles: "Tiles", split: "Split", "main-and-stack": "Main and stack", accordion: "Accordion", scrolling: "Scrolling", zones: "Zones", float: "Float", free: "Free", snap: "Snap" }[kind]} layout.`);
  }
  const numbered = /^(Go to|Send to) /.test(key.label) && /[1-9]$/.exec(key.chord);
  const step = /^(Next Workspace|Send to next)/.test(key.label) ? 1 : /^(Previous Workspace|Send to previous)/.test(key.label) ? -1 : 0;
  if (key.group === "Workspaces" && workspaces.length) {
    const workspace = numbered ? Number(numbered[0]) - 1 : Math.min(workspaces.length - 1, Math.max(0, state.workspace + step));
    return next({ workspace }, `${workspaces[workspace] ?? workspace + 1} is showing.`);
  }
  return next({}, `${key.label}.`);
}

export function useDemo(style: StyleId, bound: BoundKey[], workspaces: string[], active: boolean) {
  const { platform } = useHost();
  const [state, setState] = useState(() => startDemo(style));
  const [was, setWas] = useState(style);
  if (was !== style) {
    setWas(style);
    setState(startDemo(style));
  }
  const press = (key: BoundKey) => setState((old) => runDemo(old, key, workspaces));
  const latest = useRef({ bound, press });
  useEffect(() => {
    latest.current = { bound, press };
  });
  useEffect(() => {
    if (!active) return;
    const onKey = (event: KeyboardEvent) => {
      const chord = recordedKey(event as unknown as ReactKeyboardEvent, "shortcut", platform);
      if (!chord || !holdsCommandModifier(chord)) return;
      const id = chordId(chord);
      const key = latest.current.bound.find((key) => key.group !== "Service mode" && !key.own && chordId(key.chord) === id);
      if (!key || key.command === "show-keys") return;
      event.preventDefault();
      event.stopPropagation();
      latest.current.press(key);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [active, platform]);
  useEffect(() => {
    if (!active) return;
    let holding = false;
    const hold = (recording: boolean) => {
      holding = recording;
      void liveWorkspaces({ kind: "recordKeys", recording }).catch(() => {});
    };
    const follow = () => {
      if (document.visibilityState !== "hidden" && document.hasFocus()) hold(true);
      else if (holding) hold(false);
    };
    follow();
    const timer = window.setInterval(follow, HOLD_KEYS_EVERY_MS);
    window.addEventListener("focus", follow);
    window.addEventListener("blur", follow);
    document.addEventListener("visibilitychange", follow);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", follow);
      window.removeEventListener("blur", follow);
      document.removeEventListener("visibilitychange", follow);
      if (holding) hold(false);
    };
  }, [active]);
  useEffect(() => {
    if (!state.pressed) return;
    const timer = window.setTimeout(() => setState((old) => ({ ...old, pressed: null })), 220);
    return () => window.clearTimeout(timer);
  }, [state.pressed, state.said]);
  return { state, press };
}
