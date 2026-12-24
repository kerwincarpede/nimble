import { useLayoutEffect, useRef } from "react";
import type { BarState, LayoutNotice } from "../api";
import { placeMessage, stopRoom, type Gave, type MessagePlace, type StopFit, type StopSide } from "./stopRoom";

const READINGS = ":scope > .bar-cap:not(.bar-preset-workspaces, .bar-error-cap, :empty)";
const SQUEEZABLE = ".bar-system-reading, .bar-device-widget, .bar-ai-reading, .bar-device-cup";
const ICONS = ".bar-network, .bar-bluetooth, .bar-teams, .bar-device-cup";
const FIGURES = ".bar-reading-ring + span, .bar-ai-value";
const STOP = 30;
const LEAST_GAP = 5;
const SMALLER_STOP = 4;
const LEAD = 10;
const SPARE = 3;
const APP_ICON = 30;
const TWO_DIGITS = 32;
const TRIM = 4;
const CLEAR = 7;
const ALERT_CHROME = 42;
const ALERT_ICON = 32;
const LEAST_WORDS = 44;
const LINE_SHARE = 0.72;
const NOTICE_LINE = 34;
const NOTICE_LABEL = 220;
const NOTICE_PICTURE = 42;

const px = (value: string) => Number.parseFloat(value) || 0;
const total = (numbers: number[]) => numbers.reduce((sum, number) => sum + number, 0);

const measuredWords = new WeakMap<HTMLElement, { told: string | null; width: number }>();

interface Zone {
  element: HTMLElement;
  start: number;
  end: number;
  app: number;
  appHidden: number;
  squeezed: number;
  shown: { date: number; figures: number; hot: number; low: number };
  parts: { date: number; figures: number; hot: number; low: number };
}

const NOTHING = { date: 0, figures: 0, hot: 0, low: 0 };

function kindOf(figure: HTMLElement): "figures" | "hot" | "low" {
  const { power, level, tone } = figure.parentElement!.dataset;
  if (power === "low") return "low";
  return level || tone === "warn" || tone === "bad" ? "hot" : "figures";
}

function zoneOf(element: HTMLElement, upright: boolean): Zone {
  const size = (part: HTMLElement) => upright ? part.offsetHeight : part.offsetWidth;
  const place = (part: HTMLElement) => upright ? part.offsetTop : part.offsetLeft;
  const caps = [...element.querySelectorAll<HTMLElement>(READINGS)].filter((cap) => size(cap) > 0);
  const zone: Zone = { element, start: 0, end: 0, app: 0, appHidden: 0, squeezed: 0, shown: { ...NOTHING }, parts: { ...NOTHING } };
  if (!caps.length) return zone;
  const last = caps[caps.length - 1];
  zone.start = place(caps[0]);
  zone.end = place(last) + size(last);
  const gave = (element.dataset.gave ?? "").split(" ");
  const add = (kind: keyof typeof NOTHING, cost: number, least = 0) => {
    zone.parts[kind] += Math.max(cost, least);
    if (!gave.includes(kind)) zone.shown[kind] += cost;
  };
  let slots = 0;
  let padded = 0;
  for (const cap of caps) {
    const app = upright ? null : cap.querySelector<HTMLElement>(":scope > .bar-front-app");
    if (app) {
      zone.app += Math.max(0, size(cap) - APP_ICON);
      const name = gave.includes("app") ? app.querySelector<HTMLElement>(".bar-front-app-name") : null;
      if (name) zone.appHidden += size(name) + px(getComputedStyle(app).columnGap);
    }
    for (const slot of cap.children) {
      const pads = slot.matches(SQUEEZABLE);
      if (upright || pads) slots += 1;
      if (pads && !slot.matches(".bar-device-clock")) padded += 1;
      if (!upright && slot.matches(ICONS)) add("hot", TRIM);
    }
    for (const date of cap.querySelectorAll<HTMLElement>(".bar-device-date")) {
      add("date", size(date) + (upright ? px(getComputedStyle(date).marginBottom) : px(getComputedStyle(date.parentElement!).columnGap)));
    }
    for (const figure of cap.querySelectorAll<HTMLElement>(FIGURES)) {
      const style = getComputedStyle(figure.parentElement!);
      add(kindOf(figure), size(figure) + px(upright ? style.rowGap : style.columnGap), upright || kindOf(figure) === "low" ? 0 : TWO_DIGITS);
    }
  }
  zone.squeezed = upright ? slots - 1 + 1.5 * padded : 2 * slots;
  return zone;
}

const squeezeOf = ({ element }: Zone) => px(element.style.getPropertyValue("--transit-squeeze"));
const bareOf = (zone: Zone) => zone.end - zone.start - zone.app - total(Object.values(zone.shown)) + squeezeOf(zone) * zone.squeezed;

function stationsOf(navs: HTMLElement[], upright: boolean, pinch: number) {
  const size = (part: HTMLElement) => upright ? part.offsetHeight : part.offsetWidth;
  return navs.map((nav) => {
    const leaving = [...nav.querySelectorAll<HTMLElement>(":scope > .bar-leaving")];
    const stops = [...nav.querySelectorAll<HTMLElement>(":scope > .bar-workspace:not(.bar-leaving)")];
    const pinched = stops.length + (nav.querySelector(":scope > .bar-overflow") ? 0.5 : 0);
    return {
      pinched,
      length: size(nav) - total(leaving.map(size)) + pinch * pinched,
      gap: stops.length ? Math.floor(size(stops[0]) + pinch) - STOP : 0,
    };
  });
}

function set(element: HTMLElement, name: string, value: string | null) {
  if (value === null) element.style.removeProperty(name);
  else if (element.style.getPropertyValue(name) !== value) element.style.setProperty(name, value);
}

function mark(element: HTMLElement, name: string, value: string | null) {
  if (value === null) delete element.dataset[name];
  else if (element.dataset[name] !== value) element.dataset[name] = value;
}

function writeFit({ element }: Pick<Zone, "element">, { gave, squeeze }: StopFit, app = false) {
  const names = app ? [...gave, "app"] : gave;
  mark(element, "gave", names.length ? names.join(" ") : null);
  set(element, "--transit-squeeze", squeeze ? `${squeeze}px` : null);
}

function clear(bar: HTMLElement) {
  for (const zone of bar.querySelectorAll<HTMLElement>(".bar-preset-zone")) writeFit({ element: zone }, { gave: [], squeeze: 0 });
  for (const surface of bar.querySelectorAll<HTMLElement>(".bar-preset-surface")) set(surface, "--transit-squeeze", null);
  for (const name of ["alert", "lean"]) mark(bar, name, null);
  for (const name of ["pinch", "alert-x", "alert-w", "notice-label", "notice-shift"]) set(bar, `--transit-${name}`, null);
}

const keptIn = (zone: Zone, { gave }: StopFit) => total((["date", "figures", "hot", "low"] as const).filter((kind) => !gave.includes(kind)).map((kind) => zone.parts[kind]));

interface Reach {
  start: number;
  end: number;
  spare: { left: number; right: number };
  accounts: number;
  camera: { left: number; right: number } | null;
  stations: { left: number; right: number } | null;
}

function wordsWidth(bar: HTMLElement, words: HTMLElement) {
  const told = words.textContent;
  const known = measuredWords.get(bar);
  if (bar.dataset.alert === "lines") {
    if (known?.told === told) return known.width;
    delete bar.dataset.alert;
  }
  const width = words.scrollWidth + 1;
  measuredWords.set(bar, { told, width });
  return width;
}

function placeAlert(bar: HTMLElement, reach: Reach): (MessagePlace & { accounts: boolean }) | null {
  const words = bar.querySelector<HTMLElement>(".bar-error-cap .bar-error-text");
  if (!words) return null;
  const { start, end, camera, stations, spare } = reach;
  const length = wordsWidth(bar, words);
  const need = ALERT_CHROME + length;
  const from = Math.max(stations?.right ?? start, camera?.right ?? 0);
  const to = Math.min(stations?.left ?? end, camera?.left ?? Infinity);
  const twoLines = Math.ceil(ALERT_CHROME + length * LINE_SHARE);
  const beside = { left: to - start - 2 * CLEAR, right: end - from - 2 * CLEAR };
  const usual = placeMessage(need, beside, spare);
  const most = { ...spare, left: spare.left + reach.accounts };
  const accounts = usual.room < twoLines && reach.accounts > 0 && beside.left + most.left > usual.room;
  const place = accounts ? { side: "left" as const, room: beside.left + most.left, makeWay: true } : usual;
  const room = Math.floor(place.room);
  const look = room >= need ? "words" : room >= ALERT_CHROME + LEAST_WORDS ? "lines" : "icon";
  const width = look === "words" ? need : look === "icon" ? ALERT_ICON : Math.min(room, twoLines);
  mark(bar, "alert", look);
  set(bar, "--transit-alert-w", `${width}px`);
  const left = place.side === "left"
    ? start - (place.makeWay ? accounts ? most.left : spare.left : 0) + CLEAR
    : end + (place.makeWay ? spare.right : 0) - CLEAR - width;
  set(bar, "--transit-alert-x", `${Math.round(left)}px`);
  return { ...place, accounts };
}

function placeNotice(bar: HTMLElement, step: boolean, reach: Reach): (MessagePlace & { short: number }) | null {
  const label = bar.querySelector<HTMLElement>(":scope > .bar-notice .bar-notice-label");
  const body = label?.closest<HTMLElement>(".bar-notice-body");
  if (!label || !body) return null;
  const { start, end, camera, stations } = reach;
  const words = step ? label.scrollWidth + 1 : Math.min(NOTICE_LABEL, label.scrollWidth + 1);
  if (camera) {
    const place = placeMessage(NOTICE_LINE + words, { left: camera.left - start - LEAD - CLEAR, right: end - camera.right - LEAD - CLEAR }, reach.spare);
    mark(bar, "lean", place.side === "left" ? "left" : null);
    set(bar, "--transit-notice-label", `${Math.floor(Math.min(words, place.room - NOTICE_LINE))}px`);
    set(bar, "--transit-notice-shift", null);
    const beside = place.side === "left" ? end - camera.right : camera.left - start;
    return { ...place, short: NOTICE_PICTURE + CLEAR - beside };
  }
  const chrome = body.offsetWidth - label.offsetWidth;
  const low = start + CLEAR;
  const high = end - CLEAR;
  const shown = Math.floor(Math.min(words, high - low - chrome));
  const half = (chrome + shown) / 2;
  const middle = stations ? (stations.left + stations.right) / 2 : bar.offsetWidth / 2;
  set(bar, "--transit-notice-label", `${shown}px`);
  set(bar, "--transit-notice-shift", `${Math.round(Math.max(low + half, Math.min(middle, high - half)) - middle)}px`);
  return null;
}

function fit(bar: HTMLElement, state: BarState, notice: LayoutNotice | null) {
  const surface = bar.querySelector<HTMLElement>(".bar-preset-surface");
  if (!surface?.offsetWidth) return;
  const upright = bar.classList.contains("bar-rail");
  const { notchWidth, notchOffset } = state.display;
  const atCamera = bar.dataset.notch !== undefined;
  const pinch = px(bar.style.getPropertyValue("--transit-pinch"));
  const navs = [...surface.querySelectorAll<HTMLElement>(".bar-preset-workspaces")];
  const stations = stationsOf(navs, upright, pinch);
  const zoneIn = (name: string) => surface.querySelector<HTMLElement>(`:scope > .bar-preset-${name}`);
  const zones = [zoneIn("start"), zoneIn("end")].flatMap((zone) => zone ? [zoneOf(zone, upright)] : []);
  const style = getComputedStyle(surface);
  const length = total(stations.map((nav) => nav.length));
  const pinched = total(stations.map((nav) => nav.pinched));
  let sides: StopSide[];
  if (upright) {
    const tightened = px(surface.style.getPropertyValue("--transit-squeeze"));
    const alert = surface.querySelector<HTMLElement>(".bar-error-cap");
    const alone = alert && getComputedStyle(alert).position !== "absolute" ? alert.offsetHeight + LEAD : 0;
    const sum = (kind: keyof typeof NOTHING) => total(zones.map((zone) => zone.parts[kind]));
    sides = [{
      room: surface.clientHeight - px(style.paddingTop) - px(style.paddingBottom) - 2 * (px(style.rowGap) + 2 * tightened) - length - alone - SPARE,
      bare: total(zones.map(bareOf)), date: sum("date"), figures: sum("figures"), hot: sum("hot"), low: sum("low"),
      squeezed: total(zones.map((zone) => Math.max(0, zone.squeezed))) + 4, pinched,
    }];
  } else {
    const inner = surface.clientWidth - px(style.paddingLeft) - px(style.paddingRight);
    sides = zones.map((zone) => {
      const beside = navs.findIndex((nav) => nav.parentElement === zone.element);
      const own = beside < 0 || !stations[beside].length ? null : stations[beside];
      const last = zone.element.classList.contains("bar-preset-end");
      return {
        room: (atCamera ? zone.element.offsetWidth - (own ? own.length + LEAD : 0) : (inner - length) / 2 - px(style.columnGap)) - SPARE,
        bare: bareOf(zone), ...zone.parts,
        squeezed: last ? zone.squeezed + (own ? 2 : 0) : 0,
        pinched: atCamera ? own?.pinched ?? 0 : pinched / 2,
      };
    });
  }
  const mostPinch = Math.max(0, Math.min(...stations.filter(({ gap }) => gap > 0).map(({ gap }) => gap)) - LEAST_GAP + SMALLER_STOP);
  const found = stopRoom(sides, Number.isFinite(mostPinch) ? mostPinch : 0);
  const fits = zones.map((_, index) => found.fits[upright ? 0 : index]);

  const failed = !upright && bar.dataset.problem !== undefined;
  const told = !upright && notice?.style === "bar";
  let appGone = false;
  if (failed || told) {
    const startAt = zones.findIndex(({ element }) => element.classList.contains("bar-preset-start"));
    const endAt = zones.findIndex(({ element }) => element.classList.contains("bar-preset-end"));
    const origin = surface.getBoundingClientRect().left;
    const rows = navs.filter((nav) => nav.childElementCount > 0).map((nav) => nav.getBoundingClientRect());
    const middle = surface.offsetWidth / 2 + (notchOffset ?? 0);
    const startZone = zones[startAt];
    const endZone = zones[endAt];
    const kept = endZone && endZone.end ? bareOf(endZone) - fits[endAt].squeeze * endZone.squeezed + keptIn(endZone, fits[endAt]) : 0;
    const reach: Reach = {
      start: startZone?.end ? startZone.end - total(Object.values(startZone.shown)) + keptIn(startZone, fits[startAt]) + startZone.appHidden : px(style.paddingLeft),
      end: (endZone?.end || surface.offsetWidth - px(style.paddingRight)) - kept,
      spare: {
        left: startZone ? startZone.app + startZone.appHidden : 0,
        right: endZone ? total((["date", "figures"] as const).filter((kind) => !fits[endAt].gave.includes(kind)).map((kind) => endZone.parts[kind])) : 0,
      },
      accounts: startZone && !fits[startAt].gave.includes("figures") ? startZone.parts.figures : 0,
      camera: atCamera ? { left: middle - notchWidth / 2, right: middle + notchWidth / 2 } : null,
      stations: rows.length ? { left: Math.min(...rows.map(({ left }) => left)) - origin, right: Math.max(...rows.map(({ right }) => right)) - origin } : null,
    };
    const said = told ? placeNotice(bar, Boolean(notice?.step), reach) : null;
    const failing = failed ? placeAlert(bar, reach) : null;
    const places = [failing, said];
    const cleared = (side: "left" | "right") => places.some((place) => place?.makeWay && place.side === side);
    const crowds = (side: "left" | "right") => said !== null && said.side !== side && said.short > 0;
    const giveUp = (...names: Gave[]) => { fits[endAt] = { ...fits[endAt], gave: [...new Set([...fits[endAt].gave, ...names])] }; };
    if (failing?.accounts) fits[startAt] = { ...fits[startAt], gave: [...fits[startAt].gave, "figures"] };
    if (cleared("right")) giveUp("date", "figures");
    else if (crowds("right") && endZone) giveUp("date", ...(said!.short > (fits[endAt].gave.includes("date") ? 0 : endZone.parts.date) ? ["figures" as const] : []));
    appGone = (cleared("left") || crowds("left")) && startAt >= 0;
  }
  if (!failed) for (const name of ["alert-x", "alert-w"]) set(bar, `--transit-${name}`, null);
  if (!failed) mark(bar, "alert", null);
  if (!told) {
    mark(bar, "lean", null);
    for (const name of ["notice-label", "notice-shift"]) set(bar, `--transit-${name}`, null);
  }
  zones.forEach((zone, index) => writeFit(zone, fits[index], appGone && zone.element.classList.contains("bar-preset-start")));
  set(surface, "--transit-squeeze", upright && fits[0]?.squeeze ? `${fits[0].squeeze}px` : null);
  set(bar, "--transit-pinch", found.pinch ? `${found.pinch}px` : null);
}

export function StopRoom({ state, failure, notice }: { state: BarState; failure: string | null; notice: LayoutNotice | null }) {
  const marker = useRef<HTMLSpanElement>(null);
  const now = useRef({ state, notice });
  const watch = useRef<() => void>(() => {});

  useLayoutEffect(() => {
    const bar = marker.current?.closest<HTMLElement>(".workspace-bar");
    if (!bar) return;
    let frame = 0;
    const later = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        fit(bar, now.current.state, now.current.notice);
        watch.current();
      });
    };
    const watched = new WeakSet<Element>();
    const observer = typeof ResizeObserver === "function" ? new ResizeObserver(later) : null;
    const arrivals = new MutationObserver(later);
    watch.current = () => {
      for (const part of bar.querySelectorAll(`.bar-preset-surface, .bar-cap:not(.bar-preset-workspaces, .bar-error-cap), ${FIGURES}, .bar-device-date`)) {
        if (watched.has(part)) continue;
        watched.add(part);
        observer?.observe(part);
        if (part.matches(".bar-cap")) arrivals.observe(part, { childList: true });
      }
    };
    for (const zone of bar.querySelectorAll(".bar-preset-zone")) arrivals.observe(zone, { childList: true });
    document.fonts?.ready.then(later).catch(() => {});
    return () => {
      observer?.disconnect();
      arrivals.disconnect();
      cancelAnimationFrame(frame);
      watch.current = () => {};
      clear(bar);
    };
  }, []);

  useLayoutEffect(() => {
    const bar = marker.current?.closest<HTMLElement>(".workspace-bar");
    if (!bar) return;
    now.current = { state, notice };
    fit(bar, state, notice);
    watch.current();
  }, [state, failure, notice]);

  return <span ref={marker} hidden />;
}
