import { useLayoutEffect, useRef } from "react";
import type { BarState, LayoutNotice } from "../api";
import { noticeRoom, tideRoom, TIGHTER, type Gone, type TideSide } from "./tideRoom";

const FIGURES = ".bar-system-reading:not([data-level]) > .bar-system-value, .bar-device-battery:not([data-power=\"low\"]) > .bar-reading-ring + span, .bar-device-volume > .bar-reading-ring + span";
const ALERTS = ".bar-system-reading[data-level] > .bar-system-value";
const BATTERY = ".bar-device-battery[data-power=\"low\"] > .bar-reading-ring + span";
const INSET = 8;
const SPARE = 3;
const FRONT_ICON = 39;
const FAIR_FRONT = 96;
const MESSAGE_ICON = 36;
const LONGEST_MESSAGE = 240;
const RAIL_FIGURES = `${FIGURES}, .bar-ai-provider-balance:not([data-tone="warn"], [data-tone="bad"]) .bar-ai-value`;
const RAIL_SLOTS = ".bar-workspace, .bar-system-reading, .bar-device-widget:not(.bar-device-clock, .bar-github), .bar-device-cup";
const NOTICE_SIDES = 13;
const NOTICE_PICTURE = 42;
const NOTICE_CLEAR = 24;
const LONGEST_NOTICE = 260;

const length = (value: string) => Number.parseFloat(value) || 0;
const total = (elements: Iterable<HTMLElement>, of: (element: HTMLElement) => number) => [...elements].reduce((sum, element) => sum + of(element), 0);

interface Axis { size: "offsetWidth" | "offsetHeight"; before: "marginLeft" | "marginTop"; after: "marginRight" | "marginBottom" }
const ACROSS: Axis = { size: "offsetWidth", before: "marginLeft", after: "marginRight" };
const DOWN: Axis = { size: "offsetHeight", before: "marginTop", after: "marginBottom" };

const pieceSize = (axis: Axis) => (piece: HTMLElement) => {
  const size = piece[axis.size];
  const style = getComputedStyle(piece);
  return size && size + length(style[axis.before]) + length(style[axis.after]) + length(getComputedStyle(piece.parentElement!).columnGap);
};

function rowSize(row: HTMLElement, axis: Axis) {
  return total(row.querySelectorAll<HTMLElement>(":scope > *"), (slot) => {
    const style = getComputedStyle(slot);
    return slot[axis.size] + length(style[axis.before]) + length(style[axis.after]);
  });
}

function sideOf(zone: HTMLElement, room: number, was: readonly string[], barWidth: number, axis: Axis): TideSide {
  const pieces = (selector: string, gone: Gone) => {
    const width = total(zone.querySelectorAll<HTMLElement>(selector), pieceSize(axis));
    return { width, hidden: was.includes(gone) ? width : 0 };
  };
  const date = pieces(".bar-device-date", "date");
  const figures = pieces(axis === DOWN ? RAIL_FIGURES : FIGURES, "figures");
  const alerts = pieces(ALERTS, "alerts");
  const battery = pieces(BATTERY, "battery");
  const side: TideSide = {
    room, date: date.width, figures: figures.width, alerts: alerts.width, battery: battery.width, dividers: 0, message: 0,
    slots: axis === DOWN ? zone.querySelectorAll(RAIL_SLOTS).length : 0,
    width: date.hidden + figures.hidden + alerts.hidden + battery.hidden,
  };
  for (const cap of zone.querySelectorAll<HTMLElement>(":scope > .bar-cap:not(:empty)")) {
    const style = getComputedStyle(cap);
    const before = length(style[axis.before]);
    side.width += before + length(style[axis.after]);
    const text = cap.querySelector<HTMLElement>(":scope > .bar-error > .bar-error-text");
    if (text) {
      side.message = Math.min(MESSAGE_ICON + text.scrollWidth, LONGEST_MESSAGE, barWidth / 5);
      continue;
    }
    if (before && !cap.classList.contains("bar-error-cap")) side.dividers += 1;
    if (cap.classList.contains("bar-preset-workspaces")) {
      side.width += rowSize(cap, axis) + length(style.paddingLeft) + length(style.paddingRight);
      continue;
    }
    const name = axis === ACROSS ? cap.querySelector<HTMLElement>(":scope > .bar-front-app > .bar-front-app-name") : null;
    side.width += name ? Math.min(FAIR_FRONT, FRONT_ICON + name.scrollWidth) : cap[axis.size];
  }
  if (was.includes("space")) side.width += TIGHTER * side.dividers;
  if (was.includes("close")) side.width += TIGHTER * side.slots;
  return side;
}

function railOf(surface: HTMLElement, was: readonly string[]): TideSide[] {
  const style = getComputedStyle(surface);
  const room = surface.offsetHeight - length(style.paddingTop) - length(style.paddingBottom) - 2 * length(style.rowGap) - SPARE;
  const zones = [...surface.querySelectorAll<HTMLElement>(":scope > .bar-preset-zone")].map((zone) => sideOf(zone, room, was, 0, DOWN));
  return zones.length ? [zones.reduce((all, zone) => ({
    room, message: 0, date: all.date + zone.date, slots: all.slots + zone.slots, width: all.width + zone.width, figures: all.figures + zone.figures,
    alerts: all.alerts + zone.alerts, battery: all.battery + zone.battery, dividers: all.dividers + zone.dividers,
  }))] : [];
}

function fit(bar: HTMLElement) {
  const surface = bar.querySelector<HTMLElement>(".bar-preset-surface");
  if (!surface?.offsetWidth) return;
  const was = bar.dataset.gone?.split(" ") ?? [];
  const barWidth = bar.offsetWidth;
  const zone = (name: string) => surface.querySelector<HTMLElement>(`:scope > .bar-preset-${name}`);
  const [start, centre, end] = [zone("start"), zone("centre"), zone("end")];
  const row = (part: HTMLElement | null) => part?.querySelector<HTMLElement>(":scope > .bar-preset-workspaces:not(:empty)");
  const side = (part: HTMLElement | null, room: number) => part ? [sideOf(part, room - SPARE, was, barWidth, ACROSS)] : [];
  const card = bar.querySelector<HTMLElement>(".bar-notice[data-style=\"bar\"]");
  const label = card?.querySelector<HTMLElement>(".bar-notice-label");
  const picture = card?.querySelector(".bar-notice-live") ? NOTICE_PICTURE : 0;
  const wanted = label ? Math.min(LONGEST_NOTICE, label.scrollWidth + 1) : 0;
  let sides: TideSide[];
  let notice = 0;
  if (bar.classList.contains("bar-rail")) sides = railOf(surface, was);
  else if (bar.dataset.notch !== undefined) {
    const offset = length(bar.style.getPropertyValue("--bar-camera-offset"));
    const half = surface.offsetWidth / 2 - length(bar.style.getPropertyValue("--bar-camera-width")) / 2 - INSET;
    sides = [...side(start, half + offset), ...side(end, half - offset)];
    const nav = row(start);
    if (label && sides.length) notice = noticeRoom(sides[0], tideRoom(sides), nav ? rowSize(nav, ACROSS) : 0, wanted + NOTICE_SIDES + (row(end) ? 0 : picture));
  } else {
    const style = getComputedStyle(surface);
    const across = surface.offsetWidth - length(style.paddingLeft) - length(style.paddingRight);
    const nav = centre && row(centre);
    if (label) notice = Math.min(wanted + picture + NOTICE_CLEAR, Math.floor(across / 3));
    const room = (across - Math.max(nav ? rowSize(nav, ACROSS) : 0, notice)) / 2 - length(style.columnGap);
    sides = bar.dataset.length === "fit" ? [] : [...side(start, room), ...side(end, room)];
  }
  const gone = tideRoom(sides);
  const left = gone.join(" ");
  if (left !== was.join(" ")) {
    if (left) bar.dataset.gone = left;
    else delete bar.dataset.gone;
  }
  if (notice) bar.style.setProperty("--tide-notice", `${notice}px`);
  else if (bar.style.getPropertyValue("--tide-notice")) bar.style.removeProperty("--tide-notice");
}

export function TideRoom({ state, failure, notice }: { state: BarState; failure?: string | null; notice: LayoutNotice | null }) {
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
      delete bar.dataset.gone;
      bar.style.removeProperty("--tide-notice");
    };
  }, []);

  useLayoutEffect(() => {
    const bar = mark.current?.closest<HTMLElement>(".workspace-bar");
    if (!bar) return;
    fit(bar);
    watch.current?.(bar);
  }, [state, failure, notice]);

  return <span ref={mark} hidden />;
}
