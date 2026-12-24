import { useLayoutEffect, useRef } from "react";
import type { BarState, LayoutNotice } from "../api";
import { nameRoom, type Dropped, type NameSide, type NamedSlot } from "./nameRoom";

const VALUES = ".bar-system-value, .bar-device-battery:not([data-power=\"low\"]) > span, .bar-device-volume > span";
const DOT = 5;
const LONGEST_NAME = 150;
const SPARE = 4;
const LONGEST_NOTICE = 220;
const CAMERA_GAP = 10;
const NOTICE_GAP = 14;
const GIVES_WAY: Record<Dropped, readonly Dropped[]> = { none: ["date", "values"], date: ["values"], values: [], tight: [] };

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

const messageOf = (bar: HTMLElement) => bar.querySelector<HTMLElement>(".bar-error-cap .bar-error-text");
const messageHidden = (text: HTMLElement | null) => text !== null && getComputedStyle(text).display === "none";

function messageCut(bar: HTMLElement) {
  const text = messageOf(bar);
  return text !== null && (text.scrollWidth > text.clientWidth || messageHidden(text));
}

function noticeSpan(bar: HTMLElement): { need: number; room: number } | null {
  const body = bar.querySelector<HTMLElement>(":scope > .bar-notice[data-style=\"bar\"] .bar-notice-body");
  const label = body?.querySelector<HTMLElement>(".bar-notice-label");
  if (!body || !label) return null;
  const words = Math.min(LONGEST_NOTICE, label.scrollWidth + 1);
  const readings = [...bar.querySelectorAll<HTMLElement>(".bar-cap:not(.bar-preset-workspaces, :empty)")].map((cap) => cap.getBoundingClientRect());
  const box = bar.getBoundingClientRect();
  if (bar.dataset.notch !== undefined) {
    const from = box.left + box.width / 2 + length(getComputedStyle(bar).getPropertyValue("--bar-camera-width")) / 2 + CAMERA_GAP;
    const to = Math.min(box.right, ...readings.filter(({ left, right }) => right > from && left < box.right).map(({ left }) => left));
    return { need: words, room: to - from - NOTICE_GAP };
  }
  const nav = bar.querySelector<HTMLElement>(".bar-preset-workspaces")?.getBoundingClientRect();
  if (!nav) return null;
  const middle = nav.left + nav.width / 2;
  const reach = Math.min(...readings.map(({ left, right }) => left > middle ? left - middle : middle - right));
  const beside = body.querySelector<HTMLElement>(".bar-notice-live");
  return { need: words, room: 2 * (reach - NOTICE_GAP) - (beside ? beside.offsetWidth + length(getComputedStyle(body).columnGap) : 0) };
}

const noticeCut = (bar: HTMLElement) => {
  const span = noticeSpan(bar);
  return span !== null && span.need > span.room;
};

function settle(bar: HTMLElement, least: Dropped) {
  bar.dataset.dropped = least;
  bar.style.removeProperty("--folio-notice");
  for (const next of GIVES_WAY[least]) {
    if (!messageCut(bar) && !noticeCut(bar)) return;
    bar.dataset.dropped = next;
  }
  const span = noticeSpan(bar);
  if (span && span.need > span.room) bar.style.setProperty("--folio-notice", `${Math.max(0, Math.floor(span.room))}px`);
}

const HELD = ["--folio-nav-at", "--folio-nav", "--folio-nav-left", "--folio-nav-right"];

function hold(bar: HTMLElement) {
  for (const name of HELD) bar.style.removeProperty(name);
  const navs = [...bar.querySelectorAll<HTMLElement>(".bar-preset-workspaces")];
  for (const nav of navs) {
    const { left, width } = nav.getBoundingClientRect();
    if (nav.dataset.half) {
      bar.style.setProperty(`--folio-nav-${nav.dataset.half}`, `${width}px`);
      continue;
    }
    const surface = nav.closest<HTMLElement>(".bar-preset-surface");
    if (!surface) continue;
    const style = getComputedStyle(surface);
    const at = left - surface.getBoundingClientRect().left - length(style.paddingLeft) - length(style.columnGap);
    bar.style.setProperty("--folio-nav-at", `${at}px`);
    bar.style.setProperty("--folio-nav", `${width}px`);
  }
}

const RAIL_STEPS: readonly { dropped: Dropped; close: boolean }[] = [
  { dropped: "none", close: false }, { dropped: "date", close: false }, { dropped: "values", close: false },
  { dropped: "values", close: true }, { dropped: "tight", close: true },
];

function fitRail(bar: HTMLElement) {
  const readings = bar.querySelector(".bar-preset-end");
  const above = bar.querySelector(".bar-preset-start");
  if (!readings || !above) return;
  for (const { dropped, close } of RAIL_STEPS) {
    bar.dataset.dropped = dropped;
    bar.toggleAttribute("data-close", close);
    if (above.getBoundingClientRect().bottom <= readings.getBoundingClientRect().top) return;
  }
}

function holdCalm(bar: HTMLElement, least: Dropped) {
  const message = bar.querySelector<HTMLElement>(".bar-error-cap");
  const problem = bar.dataset.problem;
  delete bar.dataset.problem;
  message?.style.setProperty("display", "none");
  bar.dataset.dropped = least;
  hold(bar);
  message?.style.removeProperty("display");
  if (problem !== undefined) bar.dataset.problem = problem;
  bar.dataset.held = "";
}

function fit(bar: HTMLElement) {
  if (bar.classList.contains("bar-rail")) {
    fitRail(bar);
    return;
  }
  const width = String(bar.clientWidth);
  const failing = bar.dataset.problem !== undefined;
  if (!failing || bar.dataset.fitted !== width) {
    const sides = sidesOf(bar);
    if (!sides.length) return;
    const { names, dropped, lead, front } = nameRoom(sides);
    bar.dataset.names = names ? "all" : "current";
    bar.dataset.least = dropped;
    bar.dataset.fitted = width;
    delete bar.dataset.held;
    bar.style.setProperty("--folio-lead", `${lead}px`);
    if (Number.isFinite(front)) bar.style.setProperty("--folio-front", `${front}px`);
    else bar.style.removeProperty("--folio-front");
  }
  const least = (bar.dataset.least ?? "none") as Dropped;
  if (failing && bar.dataset.held === undefined) holdCalm(bar, least);
  settle(bar, least);
}

export function NameRoom({ state, problem, notice }: { state: BarState; problem: boolean; notice: LayoutNotice | null }) {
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
      delete bar.dataset.close;
      delete bar.dataset.least;
      delete bar.dataset.fitted;
      delete bar.dataset.held;
      bar.style.removeProperty("--folio-lead");
      bar.style.removeProperty("--folio-front");
      bar.style.removeProperty("--folio-notice");
      for (const name of HELD) bar.style.removeProperty(name);
    };
  }, []);

  useLayoutEffect(() => {
    const bar = mark.current?.closest<HTMLElement>(".workspace-bar");
    if (!bar) return;
    fit(bar);
    watch.current?.(bar);
  }, [state, problem, notice]);

  return <span ref={mark} hidden />;
}
