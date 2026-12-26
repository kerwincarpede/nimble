import { memo } from "react";
import type { BarState, LayoutNotice } from "../api";
import { nameRoom, type Dropped, type NameSide, type NamedSlot } from "./nameFit";
import { noticeWords } from "../notice/layoutNotice";
import { useRoom } from "./useRoom";
import { hideWidgets, showWidgets } from "./widgetRoom";

const VALUES = ".bar-system-reading:not([data-level]) > .bar-system-value, .bar-device-battery:not([data-power=\"low\"]) > span, .bar-device-volume > span";
const HOT = ".bar-system-reading[data-level] > .bar-system-value";
const DOT = 5;
const LONGEST_NAME = 150;
const SPARE = 4;
const LONGEST_NOTICE = 220;
const CAMERA_GAP = 10;
const NOTICE_GAP = 14;
const GIVES_WAY: readonly Dropped[] = ["date", "values", "hot"];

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

function sideOf(caps: HTMLElement[], slots: HTMLElement[], room: number, dropped: readonly string[]): NameSide {
  const side = { room, slots: slots.map(slotOf), front: 0, date: 0, values: 0, hot: 0 };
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
    for (const value of cap.querySelectorAll<HTMLElement>(HOT)) side.hot += spanOf(value);
  }
  for (const name of ["date", "values", "hot"] as const) if (dropped.includes(name)) side.room -= side[name];
  return side;
}

const zonesOf = (bar: HTMLElement) => [...bar.querySelectorAll<HTMLElement>(".bar-preset-zone")];
const droppedIn = (zone: HTMLElement | null) => zone?.dataset.dropped?.split(" ") ?? [];

function drop(zone: HTMLElement, names: readonly string[]) {
  const dropped = names.join(" ");
  if (!dropped) delete zone.dataset.dropped;
  else if (zone.dataset.dropped !== dropped) zone.dataset.dropped = dropped;
}

interface Measured { zones: HTMLElement[]; side: NameSide }

function sidesOf(bar: HTMLElement): Measured[] {
  const navs = [...bar.querySelectorAll<HTMLElement>(".bar-preset-workspaces")];
  const capsIn = (within: Element) => [...within.querySelectorAll<HTMLElement>(".bar-cap:not(.bar-preset-workspaces, .bar-error-cap, :empty)")];
  const slotsIn = (nav: HTMLElement) => [...nav.querySelectorAll<HTMLElement>(":scope > button")];
  if (bar.dataset.notch !== undefined) {
    return navs.flatMap((nav) => {
      const zone = nav.parentElement!;
      return zone.offsetWidth ? [{ zones: [zone], side: sideOf(capsIn(zone), slotsIn(nav), zone.offsetWidth - SPARE, droppedIn(zone)) }] : [];
    });
  }
  const surface = bar.querySelector<HTMLElement>(".bar-preset-surface");
  if (!surface?.offsetWidth || !navs.length) return [];
  const style = getComputedStyle(surface);
  const room = surface.offsetWidth - length(style.paddingLeft) - length(style.paddingRight) - 2 * length(style.columnGap) - SPARE;
  const zones = zonesOf(bar);
  return [{ zones, side: sideOf(capsIn(surface), navs.flatMap(slotsIn), room, droppedIn(zones[0])) }];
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
  const words = Math.min(LONGEST_NOTICE, noticeWords(label));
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

const leastOf = (zone: HTMLElement) => zone.dataset.least?.split(" ").filter(Boolean) ?? [];
const restore = (bar: HTMLElement) => { for (const zone of zonesOf(bar)) drop(zone, leastOf(zone)); };

function settle(bar: HTMLElement) {
  restore(bar);
  bar.style.removeProperty("--folio-notice");
  const zones = bar.dataset.notch === undefined ? zonesOf(bar) : [...bar.querySelectorAll<HTMLElement>(".bar-preset-end")];
  for (const next of GIVES_WAY) {
    if (!messageCut(bar) && !noticeCut(bar)) return;
    for (const zone of zones) drop(zone, [...new Set([...droppedIn(zone), next])]);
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

const RAIL_STEPS: readonly { dropped: readonly Dropped[]; close: boolean }[] = [
  { dropped: [], close: false }, { dropped: ["date"], close: false }, { dropped: ["date", "values", "hot"], close: false },
  { dropped: ["date", "values", "hot"], close: true }, { dropped: ["date", "values", "hot", "tight"], close: true },
];

function fitRail(bar: HTMLElement) {
  const readings = bar.querySelector(".bar-preset-end");
  const above = bar.querySelector(".bar-preset-start");
  if (!readings || !above) return;
  for (const { dropped, close } of RAIL_STEPS) {
    for (const zone of zonesOf(bar)) drop(zone, dropped);
    bar.toggleAttribute("data-close", close);
    if (above.getBoundingClientRect().bottom <= readings.getBoundingClientRect().top) return;
  }
}

function holdCalm(bar: HTMLElement) {
  const message = bar.querySelector<HTMLElement>(".bar-error-cap");
  const problem = bar.dataset.problem;
  delete bar.dataset.problem;
  message?.style.setProperty("display", "none");
  restore(bar);
  hold(bar);
  message?.style.removeProperty("display");
  if (problem !== undefined) bar.dataset.problem = problem;
  bar.dataset.held = "";
}

function fitNames(bar: HTMLElement) {
  if (bar.classList.contains("bar-rail")) {
    fitRail(bar);
    return;
  }
  const width = String(bar.clientWidth);
  const failing = bar.dataset.problem !== undefined;
  if (!failing || bar.dataset.fitted !== width) {
    const sides = sidesOf(bar);
    if (!sides.length) return;
    const { sides: fits, lead, front } = nameRoom(sides.map(({ side }) => side));
    sides.forEach(({ zones }, index) => {
      for (const zone of zones) {
        zone.dataset.names = fits[index].names ? "all" : "current";
        zone.dataset.least = fits[index].dropped.join(" ");
      }
    });
    bar.dataset.fitted = width;
    delete bar.dataset.held;
    bar.style.setProperty("--folio-lead", `${lead}px`);
    if (Number.isFinite(front)) bar.style.setProperty("--folio-front", `${front}px`);
    else bar.style.removeProperty("--folio-front");
  }
  if (failing && bar.dataset.held === undefined) holdCalm(bar);
  settle(bar);
}

function fit(bar: HTMLElement) {
  showWidgets(bar);
  const refit = () => fitNames(bar);
  refit();
  hideWidgets(bar, refit);
}

function clear(bar: HTMLElement) {
  showWidgets(bar);
  for (const name of ["close", "fitted", "held"]) delete bar.dataset[name];
  for (const zone of zonesOf(bar)) for (const name of ["names", "dropped", "least"]) delete zone.dataset[name];
  for (const name of ["--folio-lead", "--folio-front", "--folio-notice", ...HELD]) bar.style.removeProperty(name);
}

export const NameRoom = memo(function NameRoom(shown: { state: BarState; problem: boolean; notice: LayoutNotice | null }) {
  return <span ref={useRoom(shown, fit, clear)} hidden />;
});
