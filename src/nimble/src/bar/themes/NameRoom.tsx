import { useLayoutEffect, useRef } from "react";
import type { BarState } from "../api";
import { nameRoom, type NameSide, type NamedSlot } from "./nameRoom";

const VALUES = ".bar-system-value, .bar-device-battery:not([data-power=\"low\"]) > span, .bar-device-volume > span";
const DOT = 5;
const LONGEST_NAME = 150;
const SPARE = 4;

const length = (value: string) => Number.parseFloat(value) || 0;

function slotOf(button: HTMLElement): NamedSlot {
  const name = button.querySelector<HTMLElement>(".bar-slot-name");
  if (button.classList.contains("bar-overflow")) return { bare: button.offsetWidth, name: 0, current: false };
  const number = button.querySelector<HTMLElement>(".bar-slot-number") ?? button.querySelector<HTMLElement>("span:not([hidden])");
  const style = getComputedStyle(button);
  const pad = length(style.getPropertyValue("--folio-slot-pad"));
  const gap = length(style.columnGap);
  return {
    bare: 2 * pad + DOT + gap + (number?.offsetWidth ?? 0),
    name: name ? Math.min(LONGEST_NAME, name.scrollWidth + 1) + gap : 0,
    current: button.hasAttribute("aria-current"),
  };
}

const spanOf = (element: HTMLElement) => element.offsetWidth + length(getComputedStyle(element.parentElement!).columnGap);

function sideOf(caps: HTMLElement[], slots: HTMLElement[], room: number, dropped: string | undefined): NameSide {
  const side = { room, slots: slots.map(slotOf), front: 0, date: 0, values: 0 };
  for (const cap of caps) {
    const app = cap.querySelector<HTMLElement>(":scope > .bar-front-app");
    const appName = app?.querySelector<HTMLElement>(".bar-front-app-name");
    if (app && appName) {
      const front = Math.min(190, app.offsetWidth - appName.offsetWidth + appName.scrollWidth + 1);
      side.front += front;
      side.room -= cap.offsetWidth - app.offsetWidth;
      continue;
    }
    side.room -= cap.offsetWidth;
    for (const date of cap.querySelectorAll<HTMLElement>(".bar-device-date")) side.date += spanOf(date);
    for (const value of cap.querySelectorAll<HTMLElement>(VALUES)) side.values += spanOf(value);
  }
  if (dropped === "date" || dropped === "values" || dropped === "tight") side.room -= side.date;
  if (dropped === "values" || dropped === "tight") side.room -= side.values;
  return side;
}

function sidesOf(bar: HTMLElement): NameSide[] {
  const dropped = bar.dataset.dropped;
  const navs = [...bar.querySelectorAll<HTMLElement>(".bar-preset-workspaces")];
  const capsIn = (within: Element) => [...within.querySelectorAll<HTMLElement>(".bar-cap:not(.bar-preset-workspaces, .bar-error-cap, :empty)")];
  const slotsIn = (nav: HTMLElement) => [...nav.querySelectorAll<HTMLElement>(":scope > button")];
  if (bar.dataset.notch !== undefined) {
    return navs.flatMap((nav) => {
      const zone = nav.parentElement!;
      return zone.offsetWidth ? [sideOf(capsIn(zone), slotsIn(nav), zone.offsetWidth - SPARE, dropped)] : [];
    });
  }
  const surface = bar.querySelector<HTMLElement>(".bar-preset-surface");
  if (!surface?.offsetWidth || !navs.length) return [];
  const style = getComputedStyle(surface);
  const room = surface.offsetWidth - length(style.paddingLeft) - length(style.paddingRight) - 2 * length(style.columnGap) - SPARE;
  return [sideOf(capsIn(surface), navs.flatMap(slotsIn), room, dropped)];
}

function fit(bar: HTMLElement) {
  if (bar.dataset.problem !== undefined && bar.dataset.names !== undefined) return;
  const sides = sidesOf(bar);
  if (!sides.length) return;
  const { names, dropped, lead, front } = nameRoom(sides);
  bar.dataset.names = names ? "all" : "current";
  bar.dataset.dropped = dropped;
  bar.style.setProperty("--folio-lead", `${lead}px`);
  if (Number.isFinite(front)) bar.style.setProperty("--folio-front", `${front}px`);
  else bar.style.removeProperty("--folio-front");
}

export function NameRoom({ state }: { state: BarState }) {
  const mark = useRef<HTMLSpanElement>(null);
  const watch = useRef<((bar: HTMLElement) => void) | null>(null);

  useLayoutEffect(() => {
    const bar = mark.current?.closest<HTMLElement>(".workspace-bar");
    if (!bar) return;
    let frame = 0;
    const later = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => fit(bar));
    };
    const watched = new WeakSet<Element>();
    const observer = typeof ResizeObserver === "function" ? new ResizeObserver(later) : null;
    watch.current = () => {
      for (const part of bar.querySelectorAll(".bar-preset-surface, .bar-cap:not(.bar-preset-workspaces, .bar-error-cap)")) {
        if (watched.has(part)) continue;
        watched.add(part);
        observer?.observe(part);
      }
    };
    document.fonts?.ready.then(later).catch(() => {});
    return () => {
      observer?.disconnect();
      cancelAnimationFrame(frame);
      watch.current = null;
      delete bar.dataset.names;
      delete bar.dataset.dropped;
      bar.style.removeProperty("--folio-lead");
      bar.style.removeProperty("--folio-front");
    };
  }, []);

  useLayoutEffect(() => {
    const bar = mark.current?.closest<HTMLElement>(".workspace-bar");
    if (!bar) return;
    fit(bar);
    watch.current?.(bar);
  }, [state]);

  return <span ref={mark} hidden />;
}
