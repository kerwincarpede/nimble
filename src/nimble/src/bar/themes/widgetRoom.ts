import { GIVES, type Given } from "./flankFit";

const WIDGETS: Partial<Record<Given, string>> = {
  teams: ".bar-teams", github: ".bar-github", bluetooth: ".bar-bluetooth", network: ".bar-network", volume: ".bar-device-volume",
  ai: ".bar-ai-reading", memory: ".bar-system-memory", cpu: ".bar-system-cpu", battery: ".bar-device-battery", frontApp: ".bar-front-app",
};
const HIDEABLE = GIVES.filter((name) => WIDGETS[name]);
const PIECES = ".bar-workspace:not(.bar-leaving), .bar-overflow:not(.bar-leaving), .bar-cap:not(.bar-preset-workspaces, .bar-error-cap) > *";
const READINGS = ".bar-system-reading, .bar-device-widget, .bar-ai-reading";
const TOUCH = 1.5;

interface Span { from: number; to: number }
interface Piece extends Span { zone: HTMLElement }

export function without(zone: HTMLElement, given: readonly Given[]) {
  const names = given.join(" ");
  if (!names) delete zone.dataset.without;
  else if (zone.dataset.without !== names) zone.dataset.without = names;
  const gone = given.flatMap((name) => WIDGETS[name] ?? []).join();
  for (const cap of zone.querySelectorAll<HTMLElement>(":scope > .bar-cap:not(.bar-preset-workspaces, .bar-error-cap)")) {
    cap.toggleAttribute("data-spent", Boolean(gone) && cap.childElementCount > 0 && [...cap.children].every((widget) => widget.matches(gone)));
  }
}

export function crowded<Zone>(pieces: readonly (Span & { zone: Zone })[], edges: Span, camera: Span | null): Set<Zone> {
  const zones = new Set<Zone>();
  const inOrder = [...pieces].sort((a, b) => a.from - b.from);
  inOrder.forEach((piece, index) => {
    const next = inOrder[index + 1];
    if (next && piece.to > next.from + TOUCH) zones.add(piece.zone).add(next.zone);
    if (piece.from < edges.from - TOUCH || piece.to > edges.to + TOUCH) zones.add(piece.zone);
    if (camera && piece.to > camera.from + TOUCH && piece.from < camera.to - TOUCH) zones.add(piece.zone);
  });
  return zones;
}

const zonesOf = (bar: HTMLElement) => [...bar.querySelectorAll<HTMLElement>(".bar-preset-zone")];

function crowdedZones(bar: HTMLElement, surface: HTMLElement) {
  const upright = bar.classList.contains("bar-rail");
  const span = (element: Element): Span => {
    const box = element.getBoundingClientRect();
    return upright ? { from: box.top, to: box.bottom } : { from: box.left, to: box.right };
  };
  const [whole, inner] = [span(bar), span(surface)];
  const style = getComputedStyle(surface);
  const [before, after] = (upright ? [style.paddingTop, style.paddingBottom] : [style.paddingLeft, style.paddingRight]).map((side) => Number.parseFloat(side) || 0);
  const pieces = zonesOf(bar).flatMap((zone) => [...zone.querySelectorAll<HTMLElement>(PIECES)].flatMap((piece): Piece[] => {
    const place = span(piece);
    return place.to > place.from && getComputedStyle(piece).visibility !== "hidden" ? [{ ...place, zone }] : [];
  }));
  const width = Number.parseFloat(bar.style.getPropertyValue("--bar-camera-width")) || 0;
  const offset = Number.parseFloat(bar.style.getPropertyValue("--bar-camera-offset")) || 0;
  const middle = (whole.from + whole.to) / 2 + offset;
  const camera = !upright && bar.dataset.notch !== undefined && width ? { from: middle - width / 2, to: middle + width / 2 } : null;
  return crowded(pieces, { from: Math.max(whole.from, inner.from + before), to: Math.min(whole.to, inner.to - after) }, camera);
}

const hiddenLast = new WeakMap<HTMLElement, Map<HTMLElement, Given[]>>();
const fittedAs = new WeakMap<HTMLElement, string>();

function showWidgets(bar: HTMLElement) {
  for (const zone of bar.querySelectorAll<HTMLElement>(".bar-preset-zone[data-without]")) without(zone, []);
}

function hideAsBefore(bar: HTMLElement, surface: HTMLElement) {
  const last = hiddenLast.get(bar);
  if (!last?.size) return false;
  for (const [zone, names] of last) without(zone, names.slice(0, -1));
  const short = crowdedZones(bar, surface);
  if (![...last.keys()].every((zone) => short.has(zone))) return false;
  for (const [zone, names] of last) without(zone, names);
  return crowdedZones(bar, surface).size === 0;
}

function hideWidgets(bar: HTMLElement, refit: () => void) {
  const surface = bar.querySelector<HTMLElement>(".bar-preset-surface");
  if (!surface || !crowdedZones(bar, surface).size) return;
  refit();
  let zones = crowdedZones(bar, surface);
  if (!zones.size) return;
  if (hideAsBefore(bar, surface)) return;
  showWidgets(bar);
  const hidden = new Map<HTMLElement, Given[]>();
  hiddenLast.set(bar, hidden);
  for (const name of HIDEABLE) {
    if (!zones.size) return;
    const holding = [...zones].filter((zone) => zone.querySelector(WIDGETS[name]!));
    if (!holding.length) continue;
    for (const zone of holding) {
      const names = [...hidden.get(zone) ?? [], name];
      hidden.set(zone, names);
      without(zone, names);
    }
    zones = crowdedZones(bar, surface);
  }
}

function looksOf(bar: HTMLElement) {
  const looks: string[] = [];
  const add = (element: HTMLElement, held: boolean, reading: boolean) => {
    for (const { name, value } of element.attributes) {
      if (name === "class" || (name.startsWith("data-") && name !== "data-panel-trigger") || (held && name === "style")) looks.push(name, value);
    }
    looks.push(`${element.offsetWidth} ${element.offsetHeight} ${element.scrollWidth}`);
    for (const node of element.childNodes) {
      if (node instanceof Text) looks.push(reading ? node.data.replace(/\d/g, "0") : node.data);
    }
  };
  const walk = (element: HTMLElement, reading: boolean) => {
    const inReading = reading || element.matches(READINGS);
    add(element, element.matches(".bar-preset-surface, .bar-preset-zone"), inReading);
    if (element.matches(".bar-workspace") && !element.querySelector(".bar-slot-name")) return;
    for (const child of element.children) if (child instanceof HTMLElement && !child.matches(".visually-hidden")) walk(child, inReading);
  };
  add(bar, true, false);
  for (const part of bar.querySelectorAll<HTMLElement>(":scope > .bar-preset-surface, :scope > .bar-notice")) walk(part, false);
  return looks.join("\n");
}

export function fitWidgets(bar: HTMLElement, refit: () => void) {
  if (fittedAs.get(bar) === looksOf(bar)) return;
  showWidgets(bar);
  refit();
  hideWidgets(bar, refit);
  fittedAs.set(bar, looksOf(bar));
}

export function forgetWidgets(bar: HTMLElement) {
  showWidgets(bar);
  hiddenLast.delete(bar);
  fittedAs.delete(bar);
}
