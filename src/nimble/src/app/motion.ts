import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useLayoutEffect, useRef, useSyncExternalStore, type RefObject } from "react";

const EASE = "cubic-bezier(.3,.7,.1,1)";

export const REDUCED_MOTION_EVENT = "appearance://reduced-motion";
const REDUCED = "(prefers-reduced-motion: reduce)";

let told: boolean | null = null;
const listeners = new Set<() => void>();
const reducedRules = new Set<CSSMediaRule>();

export function reducedMotionQuery(): MediaQueryList | null {
  return typeof window.matchMedia === "function" ? window.matchMedia(REDUCED) : null;
}

export function reducedMotion(query?: MediaQueryList | null): boolean {
  return told ?? Boolean((query === undefined ? reducedMotionQuery() : query)?.matches);
}

export function onReducedMotion(listener: () => void, query = reducedMotionQuery()): () => void {
  listeners.add(listener);
  query?.addEventListener?.("change", listener);
  return () => {
    listeners.delete(listener);
    query?.removeEventListener?.("change", listener);
  };
}

export function useReducedMotion(): boolean {
  return useSyncExternalStore(onReducedMotion, reducedMotion);
}

function switchStyles(sheets: Iterable<CSSStyleSheet>) {
  for (const sheet of sheets) {
    for (const rule of sheet.cssRules) {
      if ("media" in rule && (rule as CSSMediaRule).media.mediaText === REDUCED) reducedRules.add(rule as CSSMediaRule);
    }
  }
  const query = told === null ? REDUCED : told ? "all" : "not all";
  for (const rule of reducedRules) rule.media.mediaText = query;
}

function switchLoaded({ target }: Event) {
  if (told === null || !(target instanceof HTMLLinkElement || target instanceof HTMLStyleElement)) return;
  if (target.sheet) switchStyles([target.sheet]);
}

function tell(reduced: boolean | null) {
  if (reduced === told) return;
  told = reduced;
  switchStyles(document.styleSheets);
  for (const listener of [...listeners]) listener();
}

export function followReducedMotion(): () => void {
  let heard = false;
  const hear = (reduced: boolean | null) => {
    heard = true;
    tell(reduced);
  };
  const stop = listen<boolean>(REDUCED_MOTION_EVENT, (event) => hear(event.payload));
  stop
    .catch(() => {})
    .then(() => invoke<boolean | null>("reduced_motion"))
    .then((reduced) => { if (!heard) tell(reduced); })
    .catch(() => {});
  document.addEventListener("load", switchLoaded, true);
  return () => {
    heard = true;
    document.removeEventListener("load", switchLoaded, true);
    tell(null);
    reducedRules.clear();
    void stop.then((unlisten) => unlisten()).catch(() => {});
  };
}

interface Place {
  left: number;
  top: number;
}

function placeIn(root: Place, element: Element): Place {
  const { left, top } = element.getBoundingClientRect();
  return { left: left - root.left, top: top - root.top };
}

export function useFlip(container: RefObject<HTMLElement | null>, order: unknown, rows = ":scope > [data-k]") {
  const last = useRef(new Map<string, Place>());
  const running = useRef(new Map<string, Animation>());
  useLayoutEffect(() => {
    const root = container.current;
    if (!root) return;
    const origin = root.getBoundingClientRect();
    const elements = [...root.querySelectorAll<HTMLElement>(rows)].map((element) => ({ element, key: element.dataset.k ?? "", seen: placeIn(origin, element) }));
    for (const animation of running.current.values()) animation.cancel();
    running.current.clear();
    const moved = elements.map((row) => ({ ...row, settled: placeIn(origin, row.element) }));
    if (!reducedMotion() && typeof Element.prototype.animate === "function") {
      for (const { element, key, seen, settled } of moved) {
        const before = last.current.get(key);
        if (!before) continue;
        const dx = before.left - settled.left + (seen.left - settled.left);
        const dy = before.top - settled.top + (seen.top - settled.top);
        if (Math.abs(dx) > 0.5 || Math.abs(dy) > 0.5) {
          const animation = element.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: "none" }], { duration: 240, easing: EASE });
          if (animation) running.current.set(key, animation);
        }
      }
    }
    last.current = new Map(moved.map(({ key, settled }) => [key, settled]));
  }, [container, order, rows]);
}
