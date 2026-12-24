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

export const LEAVING = "bar-leaving";
export const QUICK_SWITCH_MS = 300;
const LEAVE_MS = 80;
const RIM = { ms: 320, easing: "cubic-bezier(.23, 1, .32, 1)" } as const;

function turnRim(root: HTMLElement | null) {
  const island = islandOf(root);
  if (island) {
    island.turnRim();
    return;
  }
  const surface = root?.querySelector<HTMLElement>(".bar-preset-surface");
  if (!canAnimate(surface)) return;
  surface.animate([{ "--rim-angle": "45deg" }, { "--rim-angle": "405deg" }], { duration: RIM.ms, easing: RIM.easing, pseudoElement: "::after" });
}

function runLight(root: HTMLElement | null, moved: number, speed: number) {
  const light = root?.querySelector<HTMLElement>(".bar-sweep > i");
  if (!canAnimate(light) || Math.abs(moved) < 0.5) return;
  const [from, to] = moved < 0 ? ["250%", "-100%"] : ["-100%", "250%"];
  light.animate([
    { transform: `translateX(${from})`, opacity: 0 },
    { opacity: 1, offset: 0.4 },
    { transform: `translateX(${to})`, opacity: 0 },
  ], { duration: BASE_MS.base * speed, easing: MOVE_EASE });
}

function finishColours(slot: HTMLElement) {
  for (const animation of slot.getAnimations?.({ subtree: true }) ?? []) {
    const property = (animation as Partial<CSSTransition>).transitionProperty;
    if (property && property !== "transform") animation.finish();
  }
}

function fadeHighlight(slot: HTMLElement) {
  const row = slot.parentElement;
  if (!row || !canAnimate(slot)) return;
  const box = slot.getBoundingClientRect();
  const copy = slot.cloneNode(true) as HTMLElement;
  copy.classList.add(LEAVING);
  copy.setAttribute("aria-current", "true");
  copy.setAttribute("aria-hidden", "true");
  copy.setAttribute("inert", "");
  copy.toggleAttribute("data-first", slot === row.firstElementChild);
  for (const name of ["title", "aria-describedby", "data-panel-trigger", "data-showing-elsewhere"]) copy.removeAttribute(name);
  for (const described of copy.querySelectorAll("[id]")) described.remove();
  Object.assign(copy.style, {
    position: "absolute", zIndex: "2", top: "0", left: "0", margin: "0", minWidth: "0", pointerEvents: "none",
    width: `${box.width}px`, height: `${box.height}px`,
  });
  row.append(copy);
  const origin = copy.getBoundingClientRect();
  copy.style.left = `${box.left - origin.left}px`;
  copy.style.top = `${box.top - origin.top}px`;
  const remove = () => { copy.remove(); };
  copy.animate([{ opacity: 1 }, { opacity: 0 }], { duration: LEAVE_MS, easing: "linear", fill: "forwards" }).finished.then(remove, remove);
}

interface SwitchLook {
  enabled: boolean;
  speed: number;
  sweep?: boolean;
  rim?: boolean;
}

export function useWorkspaceSwitch(root: RefObject<HTMLElement | null>, current: string | null, { enabled, speed, sweep = false, rim = false }: SwitchLook) {
  const last = useRef<{ name: string | null; slot: HTMLElement; left: number; switchedAt: number } | null>(null);
  useLayoutEffect(() => {
    const previous = last.current;
    if (previous && previous.name === current) return;
    for (const copy of root.current?.querySelectorAll(`.${LEAVING}`) ?? []) copy.remove();
    const slot = root.current?.querySelector<HTMLElement>("nav [aria-current]");
    if (!slot) {
      last.current = null;
      return;
    }
    const { left } = slot.getBoundingClientRect();
    const at = performance.now();
    last.current = { name: current, slot, left, switchedAt: previous ? at : -Infinity };
    if (!enabled || !previous) return;
    finishColours(previous.slot);
    finishColours(slot);
    if (at - previous.switchedAt < QUICK_SWITCH_MS || !canAnimate(slot)) return;
    if (previous.slot.isConnected && previous.slot !== slot) fadeHighlight(previous.slot);
    if (sweep) runLight(root.current, left - previous.left, speed);
    if (rim) turnRim(root.current);
  }, [root, current, enabled, speed, sweep, rim]);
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

/** Sent by a panel once its window has taken the size of its content. */
export const FITTED_EVENT = "bar:fitted";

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
