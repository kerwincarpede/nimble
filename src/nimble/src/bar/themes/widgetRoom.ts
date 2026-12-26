import { GIVES, type Given } from "./flankFit";

const WIDGETS: Partial<Record<Given, string>> = {
  teams: ".bar-teams", github: ".bar-github", bluetooth: ".bar-bluetooth", network: ".bar-network", volume: ".bar-device-volume",
  ai: ".bar-ai-reading", memory: ".bar-system-memory", cpu: ".bar-system-cpu", battery: ".bar-device-battery", frontApp: ".bar-front-app",
};
const HIDEABLE = GIVES.filter((name) => WIDGETS[name]);
const PIECES = ".bar-workspace:not(.bar-leaving), .bar-overflow:not(.bar-leaving), .bar-cap:not(.bar-preset-workspaces, .bar-error-cap) > *";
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

export function showWidgets(bar: HTMLElement) {
  for (const zone of bar.querySelectorAll<HTMLElement>(".bar-preset-zone[data-without]")) without(zone, []);
}

export function hideWidgets(bar: HTMLElement, refit: () => void) {
  const surface = bar.querySelector<HTMLElement>(".bar-preset-surface");
  if (!surface) return;
  const hidden = new Map<HTMLElement, Given[]>();
  let zones = crowdedZones(bar, surface);
  if (!zones.size) return;
  refit();
  zones = crowdedZones(bar, surface);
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
