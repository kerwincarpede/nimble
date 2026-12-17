import { useLayoutEffect, useRef, type RefObject } from "react";
import { reducedMotion } from "../app/motion";
import { islandOf } from "./island";

export const BASE_MS = { fast: 140, base: 240, slow: 420 } as const;

export function spring(bounce: number): string {
  return `cubic-bezier(.34, ${(1 + 0.56 * bounce).toFixed(2)}, .64, 1)`;
}

const MOVE_EASE = "cubic-bezier(.3, .7, .1, 1)";

function canAnimate(element: Element | null | undefined): element is HTMLElement {
  return Boolean(element) && !reducedMotion() && typeof Element.prototype.animate === "function";
}

const EASE_OUT = "cubic-bezier(.2, .8, .2, 1)";
const OVERSHOOT = "cubic-bezier(.34, 1.45, .64, 1)";

/** How a profile moves the current Workspace's marker on a switch: Nimble glides the whole slot at the look's speed, the others at their own fixed pace, each under 300 ms. */
type MarkerMove =
  | { mode: "glide"; ms: number; easing: string }
  | { mode: "fade"; ms: number; easing: string }
  | { mode: "dot"; ms: number; easing: string }
  | { mode: "wedge"; ms: number; easing: string };

const MARKER: Record<string, MarkerMove> = {
  quiet: { mode: "fade", ms: 120, easing: "linear" },
  slide: { mode: "glide", ms: 220, easing: EASE_OUT },
  rise: { mode: "glide", ms: 260, easing: EASE_OUT },
  spread: { mode: "glide", ms: 280, easing: OVERSHOOT },
  morph: { mode: "dot", ms: 240, easing: OVERSHOOT },
  snap: { mode: "wedge", ms: 165, easing: EASE_OUT },
};

export const STRETCH = {
  pill: 180,
  lead: 0.42,
  notchIn: 120,
  notchInDelay: 40,
  rim: 320,
  quint: "cubic-bezier(.23, 1, .32, 1)",
  over: "cubic-bezier(.05, .9, .1, 1.05)",
} as const;

const PILL_REACH = 4;

function turnRim(root: HTMLElement | null) {
  const island = islandOf(root);
  if (island) {
    island.turnRim();
    return;
  }
  const surface = root?.querySelector<HTMLElement>(".bar-preset-surface");
  if (!canAnimate(surface)) return;
  surface.animate([{ "--rim-angle": "45deg" }, { "--rim-angle": "405deg" }], { duration: STRETCH.rim, easing: STRETCH.quint, pseudoElement: "::after" });
}

function halfOf(marker: Element) {
  return marker.closest("nav")?.getAttribute("data-half") ?? null;
}

/** Stretches the current Workspace's pill from its old slot: its leading edge reaches the new slot first, then its trailing edge catches up. Across a camera the pill grows out of the camera's edge instead. */
function stretchPill(marker: HTMLElement, before: DOMRect, now: DOMRect, crossed: boolean, axis: "x" | "y") {
  const pseudoElement = "::before";
  const reach = `${-PILL_REACH}px`;
  const rest = axis === "y" ? { top: reach, bottom: reach } : { left: reach, right: reach };
  const [start, end] = axis === "y" ? ["top", "bottom"] as const : ["left", "right"] as const;
  const length = axis === "y" ? now.height : now.width;
  if (crossed) {
    const nav = marker.closest("nav")?.getBoundingClientRect();
    if (!nav) return;
    const camera = halfOf(marker) === "left" ? (axis === "y" ? nav.bottom : nav.right) : (axis === "y" ? nav.top : nav.left);
    const from = camera - (axis === "y" ? now.top : now.left);
    marker.animate([
      { [start]: `${from}px`, [end]: `${length - from}px`, opacity: 0 },
      { ...rest, opacity: 1 },
    ], { duration: STRETCH.notchIn, delay: STRETCH.notchInDelay, easing: STRETCH.over, fill: "backwards", pseudoElement });
    return;
  }
  const moved = axis === "y" ? before.top - now.top : before.left - now.left;
  const at = (offset: number) => ({ [start]: `${offset - PILL_REACH}px`, [end]: `${-offset - PILL_REACH}px` });
  marker.animate([
    { ...at(moved), easing: STRETCH.quint },
    { [start]: `${Math.min(moved, 0) - PILL_REACH}px`, [end]: `${-Math.max(moved, 0) - PILL_REACH}px`, offset: STRETCH.lead, easing: STRETCH.over },
    rest,
  ], { duration: STRETCH.pill, pseudoElement });
}

/** Moves the current Workspace's marker from its old slot, the way the look's motion profile does: a glide across a top or bottom bar or down a side bar, a crossfade, the dot alone sliding under the new number, or a theme's pill stretching to its new slot. */
export function useMarkerGlide(root: RefObject<HTMLElement | null>, current: string | null, enabled: boolean, speed: number, sweep = false, axis: "x" | "y" = "x", effects = "nimble", marker: "stretch" | null = null) {
  const last = useRef<{ box: DOMRect; half: string | null } | null>(null);
  const style = marker;
  useLayoutEffect(() => {
    const marker = root.current?.querySelector<HTMLElement>("nav [aria-current]");
    const now = marker?.getBoundingClientRect() ?? null;
    const previous = last.current;
    const before = previous?.box ?? null;
    last.current = now && marker ? { box: now, half: halfOf(marker) } : null;
    if (!enabled || !before || !now || !canAnimate(marker)) return;
    if (style === "stretch") {
      const crossed = previous?.half !== halfOf(marker);
      if (crossed || Math.abs(axis === "y" ? before.top - now.top : before.left - now.left) >= 0.5) {
        stretchPill(marker, before, now, crossed, axis);
        turnRim(root.current);
      }
      return;
    }
    const distance = axis === "y" ? before.top - now.top : before.left - now.left;
    if (Math.abs(distance) < 0.5) return;
    const start = { transform: axis === "y" ? `translateY(${distance}px)` : `translateX(${distance}px)` };
    const own = MARKER[effects];
    if (own) {
      const timing = { duration: own.ms, easing: own.easing };
      if (own.mode === "fade") marker.animate([{ opacity: 0.35 }, { opacity: 1 }], timing);
      else if (own.mode === "dot") marker.animate([start, { transform: "none" }], { ...timing, pseudoElement: "::after" });
      else if (own.mode === "wedge") marker.animate([{ translate: axis === "y" ? `0 ${distance}px` : `${distance}px 0` }, { translate: "0 0" }], { ...timing, pseudoElement: "::before" });
      else marker.animate([start, { transform: "none" }], timing);
      return;
    }
    marker.animate([start, { transform: "none" }], {
      duration: BASE_MS.fast * speed,
      easing: MOVE_EASE,
    });
    const light = sweep && axis === "x" ? root.current?.querySelector<HTMLElement>(".bar-sweep > i") : null;
    if (light) {
      const [from, to] = distance > 0 ? ["250%", "-100%"] : ["-100%", "250%"];
      light.animate([
        { transform: `translateX(${from})`, opacity: 0 },
        { opacity: 1, offset: 0.4 },
        { transform: `translateX(${to})`, opacity: 0 },
      ], { duration: BASE_MS.base * speed, easing: MOVE_EASE });
    }
  }, [root, current, enabled, speed, sweep, axis, effects, style]);
}

export const PANEL_MOVING = "bar-panel-moving";

function holdGlass(panel: HTMLElement, animation: { finished: Promise<unknown> }) {
  panel.classList.add(PANEL_MOVING);
  const release = () => { panel.classList.remove(PANEL_MOVING); };
  animation.finished.then(release, release);
}

let lastPanel: { left: number; width: number; height: number; at: number } | null = null;

export function rememberPanel(panel: HTMLElement) {
  const box = panel.getBoundingClientRect();
  lastPanel = { left: box.left, width: box.width, height: box.height, at: performance.now() };
}

export function movePanelFromLast(panel: HTMLElement, speed: number): boolean {
  const from = lastPanel;
  lastPanel = null;
  if (!from || performance.now() - from.at > 200 || !canAnimate(panel)) return false;
  panel.style.animation = "none";
  const box = panel.getBoundingClientRect();
  const dx = from.left - box.left;
  const narrower = Math.max(0, box.width - from.width);
  const shorter = Math.max(0, box.height - from.height);
  const shrinking = from.width > box.width + 0.5 || from.height > box.height + 0.5;
  if (Math.abs(dx) < 0.5 && narrower < 0.5 && shorter < 0.5 && !shrinking) return false;
  const round = "round var(--theme-panel-r, var(--panel-r, 16px))";
  const animation = panel.animate([
    { opacity: shrinking ? 0.45 : 1, transform: `translateX(${dx}px)`, clipPath: `inset(0 ${narrower}px ${shorter}px 0 ${round})` },
    { opacity: 1, transform: "none", clipPath: `inset(0 0 0 0 ${round})` },
  ], {
    duration: BASE_MS.fast * speed,
    easing: MOVE_EASE,
  });
  holdGlass(panel, animation);
  announce(panel);
  return true;
}

function announce(element: HTMLElement) {
  element.dispatchEvent(new Event(MOTION_EVENT, { bubbles: true }));
}

export const MOTION_EVENT = "bar:motion";

/** The inset a closing panel shrinks to: back towards the bar on its edge. */
const CLOSED: Record<string, string> = { top: "0 0 70% 0", bottom: "70% 0 0 0", left: "0 70% 0 0", right: "0 0 0 70%" };

export function closeIntoCapsule(bar: HTMLElement | null, speed: number): Promise<void> | null {
  const panel = bar?.querySelector<HTMLElement>(".bar-panel");
  if (!canAnimate(panel)) return null;
  const towards = CLOSED[bar?.getAttribute("data-side") ?? "top"] ?? CLOSED.top;
  const animation = panel.animate([
    { opacity: 1, transform: "none", clipPath: "inset(0 0 0 0 round var(--panel-r, 16px))" },
    { opacity: 0, transform: "scale(.92)", clipPath: `inset(${towards} round var(--panel-r, 16px))` },
  ], { duration: BASE_MS.fast * speed, easing: "cubic-bezier(.3, .7, .1, 1)", fill: "forwards" });
  holdGlass(panel, animation);
  announce(panel);
  return animation.finished.then(() => {}, () => {});
}
