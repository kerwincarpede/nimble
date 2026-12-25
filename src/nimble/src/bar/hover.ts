import type { BarPanelId } from "./api";
import { WIDGETS } from "./widgets";

export const HOVER_OPEN_MS = 140;
export const HOVER_SWITCH_MS = 60;
export const HOVER_CLOSE_MS = 280;

const READINGS: [string, BarPanelId][] = WIDGETS.flatMap((widget) =>
  widget.panel && widget.hover ? [[widget.hover, widget.panel]] : [],
);

const SIMPLE_CLASS = /^\.[A-Za-z0-9_-]+$/;
const CLASS_PANELS = new Map<string, BarPanelId>();
const COMPLEX_READINGS: [string, BarPanelId][] = [];
for (const [selector, panel] of READINGS) {
  if (SIMPLE_CLASS.test(selector)) CLASS_PANELS.set(selector.slice(1), panel);
  else COMPLEX_READINGS.push([selector, panel]);
}

function panelOfTrigger(trigger: HTMLButtonElement): BarPanelId | null {
  for (const name of trigger.classList) {
    const panel = CLASS_PANELS.get(name);
    if (panel) return panel;
  }
  for (const [selector, panel] of COMPLEX_READINGS) {
    if (trigger.matches(selector)) return panel;
  }
  return null;
}

export function panelTriggerFor(root: Element, id: BarPanelId) {
  const match = READINGS.find(([, panel]) => panel === id);
  return match && Array.from(root.querySelectorAll<HTMLButtonElement>("button[data-panel-trigger]"))
    .find((button) => button.matches(match[0]) && !button.closest("[inert]"));
}

function nearestFrom(buttons: Iterable<HTMLButtonElement>, x: number, y: number) {
  let nearest: HTMLButtonElement | null = null;
  let distance = Infinity;
  for (const button of buttons) {
    const box = button.getBoundingClientRect();
    if (!box.width || !box.height) continue;
    const dx = x < box.left ? box.left - x : x > box.right ? x - box.right : 0;
    const dy = y < box.top ? box.top - y : y > box.bottom ? y - box.bottom : 0;
    const gap = dx * dx + dy * dy;
    if (gap < distance) {
      distance = gap;
      nearest = button;
    }
  }
  return nearest;
}

function nearestReading(capsule: Element, x: number, y: number) {
  const children = Array.from(capsule.children);
  const buttons = children.every((child) => child.tagName === "BUTTON")
    ? children.filter((child) => child.hasAttribute("data-panel-trigger")) as HTMLButtonElement[]
    : capsule.querySelectorAll<HTMLButtonElement>("button[data-panel-trigger]");
  return nearestFrom(buttons, x, y);
}

export function hoverPanel(target: EventTarget | null, x = 0, y = 0): { id: BarPanelId; trigger: HTMLButtonElement } | null {
  if (!(target instanceof Element)) return null;
  const trigger = target.classList.contains("bar-cap")
    ? nearestReading(target, x, y)
    : target.tagName === "BUTTON" && target.hasAttribute("data-panel-trigger")
      ? target as HTMLButtonElement
      : target.closest<HTMLButtonElement>("button[data-panel-trigger]");
  if (!trigger) return null;
  const id = panelOfTrigger(trigger);
  return id ? { id, trigger } : null;
}

export function markPointed(marked: Element[], root: Element | null, target: EventTarget | null): Element[] {
  const start = target instanceof Element && root?.contains(target) ? target : null;
  if (start === (marked[0] ?? null)) return marked;
  const pointed: Element[] = [];
  for (let element = start; element && element !== root; element = element.parentElement) pointed.push(element);
  for (const element of marked) if (!pointed.includes(element)) element.removeAttribute("data-pointed");
  for (const element of pointed) if (!element.hasAttribute("data-pointed")) element.setAttribute("data-pointed", "");
  return pointed;
}
