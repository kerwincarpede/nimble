import type { BarPanelId } from "./api";

export const HOVER_OPEN_MS = 140;
export const HOVER_SWITCH_MS = 60;
export const HOVER_CLOSE_MS = 280;

const READINGS: [string, BarPanelId][] = [
  [".bar-workspace[aria-current], .bar-overflow", "overview"],
  [".bar-ai-reading", "aiUsage"],
  [".bar-system-cpu", "cpu"],
  [".bar-system-memory", "memory"],
  [".bar-network", "network"],
  [".bar-bluetooth", "bluetooth"],
  [".bar-teams", "teams"],
  [".bar-github", "github"],
  [".bar-device-battery", "battery"],
  [".bar-device-volume", "volume"],
  [".bar-device-clock", "clock"],
];

export function panelTriggerFor(root: Element, id: BarPanelId) {
  const match = READINGS.find(([, panel]) => panel === id);
  return match && Array.from(root.querySelectorAll<HTMLButtonElement>("button[data-panel-trigger]"))
    .find((button) => button.matches(match[0]) && !button.closest("[inert]"));
}

function nearestReading(capsule: Element, x: number, y: number) {
  let nearest: HTMLButtonElement | null = null;
  let distance = Infinity;
  for (const button of capsule.querySelectorAll<HTMLButtonElement>("button[data-panel-trigger]")) {
    const box = button.getBoundingClientRect();
    if (!box.width || !box.height) continue;
    const gap = Math.max(box.left - x, x - box.right, 0) ** 2 + Math.max(box.top - y, y - box.bottom, 0) ** 2;
    if (gap < distance) {
      distance = gap;
      nearest = button;
    }
  }
  return nearest;
}

export function hoverPanel(target: EventTarget | null, x = 0, y = 0): { id: BarPanelId; trigger: HTMLButtonElement } | null {
  if (!(target instanceof Element)) return null;
  const trigger = target.matches(".bar-cap")
    ? nearestReading(target, x, y)
    : target.closest<HTMLButtonElement>("button[data-panel-trigger]");
  if (!trigger) return null;
  const match = READINGS.find(([selector]) => trigger.matches(selector));
  return match ? { id: match[1], trigger } : null;
}
