import { memo } from "react";
import type { BarState } from "../api";
import { limitSlots, SLOT_LIMIT, splitSlots, type WorkspaceSlot } from "../workspaces";
import { BEFORE_WORKSPACES, flankRoom, GIVES, type FlankSide } from "./flankFit";
import { useRoom } from "./useRoom";
import { without } from "./widgetRoom";

const FIGURES = ".bar-preset-flank, .bar-device-date, .bar-system-value, .bar-ai-value, .bar-device-widget > span:not([class])";
const HOLDS = ".bar-preset-flank, .bar-preset-island, .bar-preset-zone";
const EDGE = 8;
const SPARE = 0.1;
const SLEEVE_SLOT = 30;
const USUAL_SLOT = 30;
const USUAL_COUNT = 40;
const DIGIT = 8;
const YIELDED = `[data-without~="${GIVES[BEFORE_WORKSPACES - 1]}"]`;

const px = (value: string) => Number.parseFloat(value) || 0;
const total = (numbers: number[]) => numbers.reduce((sum, number) => sum + number, 0);

function widthIn(element: HTMLElement, style = getComputedStyle(element)) {
  const exact = style.boxSizing === "border-box" ? Number.parseFloat(style.width) : Number.NaN;
  return Math.abs(exact - element.offsetWidth) <= 1 ? exact : element.offsetWidth;
}

const isRail = (bar: HTMLElement) => bar.matches(".bar-rail");

interface SlotWidths { usual: Map<string, number>; current: Map<string, number>; counts: Map<number, number> }

export interface FlankShown {
  state: BarState;
  failure: string | null;
  slots: WorkspaceSlot[];
  most: number | undefined;
  onMost: (most: number | undefined) => void;
}

interface Measured { contents: string; needs: number[]; given: number }

const known = new WeakMap<HTMLElement, SlotWidths>();
const fitted = new WeakMap<HTMLElement, Measured[]>();

function learn(bar: HTMLElement, visible: WorkspaceSlot[]): SlotWidths {
  const widths = known.get(bar) ?? { usual: new Map(), current: new Map(), counts: new Map() };
  known.set(bar, widths);
  const rail = isRail(bar);
  const sizeOf = (slot: HTMLElement, style?: CSSStyleDeclaration) => rail ? slot.offsetHeight : widthIn(slot, style);
  const buttons = bar.querySelectorAll<HTMLElement>(".bar-workspace:not(.bar-leaving)");
  if (buttons.length === visible.length) {
    visible.forEach(({ workspace, current }, index) => { (current ? widths.current : widths.usual).set(workspace.name, sizeOf(buttons[index])); });
  }
  const count = bar.querySelector<HTMLElement>(".bar-overflow:not(.bar-leaving)");
  if (count) {
    const style = getComputedStyle(count);
    const margins = rail ? px(style.marginTop) + px(style.marginBottom) : px(style.marginLeft) + px(style.marginRight);
    widths.counts.set(rail ? 0 : count.textContent.length, sizeOf(count, style) + margins);
  }
  return widths;
}

function widthOf({ usual, current }: SlotWidths, slot: WorkspaceSlot) {
  const own = (slot.current ? current : usual).get(slot.workspace.name);
  if (own !== undefined) return own;
  const others = [...(slot.current && current.size ? current : usual).values()];
  return others.length ? total(others) / others.length : USUAL_SLOT;
}

function countWidth({ counts }: SlotWidths, hidden: number, rail: boolean) {
  if (rail) return counts.get(0) ?? USUAL_SLOT;
  const digits = `+${hidden}`.length;
  const [[measured, width] = [digits, USUAL_COUNT]] = counts;
  return counts.get(digits) ?? width + (digits - measured) * DIGIT;
}

function failureWidth(cap: HTMLElement, own = widthIn(cap), style = getComputedStyle(cap)) {
  const least = Math.min(own, px(style.minWidth) || own);
  const error = cap.querySelector<HTMLElement>(".bar-error");
  const text = cap.querySelector<HTMLElement>(".bar-error-text");
  if (!error || !text || cap.closest(YIELDED)) return least;
  const most = px(getComputedStyle(error).maxWidth) || Infinity;
  return Math.max(least, own - error.offsetWidth + Math.min(most, error.offsetWidth - text.offsetWidth + text.scrollWidth));
}

function natural(element: HTMLElement): number {
  if (!element.offsetWidth) return 0;
  const style = getComputedStyle(element);
  if (element.matches(HOLDS)) {
    const parts = [...element.children].filter((part): part is HTMLElement => part instanceof HTMLElement).map(natural).filter((width) => width > 0);
    return total(parts) + px(style.columnGap) * Math.max(0, parts.length - 1) + px(style.paddingLeft) + px(style.paddingRight);
  }
  const own = widthIn(element, style);
  const margins = element.dataset.beside === undefined ? px(style.marginLeft) + px(style.marginRight) : 0;
  if (element.matches(".bar-error-cap")) return failureWidth(element, own, style) + margins;
  const app = element.querySelector<HTMLElement>(":scope > .bar-front-app");
  const name = app?.querySelector<HTMLElement>(".bar-front-app-name:not(.visually-hidden)");
  if (!app || !name || style.flexShrink === "0") return own + (app && style.flexShrink !== "0" ? 0 : margins);
  const look = getComputedStyle(app);
  const full = widthIn(app, look);
  const shown = getComputedStyle(name).position === "absolute" ? 0 : name.offsetWidth + px(look.columnGap);
  return own - full + Math.max(px(look.minWidth), full - shown);
}

function roomOf(zone: HTMLElement) {
  if (zone.matches(".bar-preset-flank") || getComputedStyle(zone).maxWidth === "none") return widthIn(zone);
  const { width } = zone.style;
  zone.style.width = "100vw";
  const room = widthIn(zone);
  zone.style.width = width;
  return room;
}

function fullWidth(surface: HTMLElement) {
  const failure = surface.querySelector<HTMLElement>(".bar-error-cap");
  surface.style.maxWidth = "none";
  if (failure) failure.style.width = `${failureWidth(failure)}px`;
  const width = widthIn(surface);
  surface.style.removeProperty("max-width");
  failure?.style.removeProperty("width");
  return width;
}

interface Side {
  zones: HTMLElement[];
  room: () => number;
  width: () => number;
  workspaces: (most: number) => number;
  roomy: () => boolean;
}

function railSides(bar: HTMLElement, surface: HTMLElement | null, all: Side["workspaces"]): Side[] {
  const zones = [...bar.querySelectorAll<HTMLElement>(".bar-preset-zone")];
  if (bar.dataset.length === "fit" && surface) {
    const room = () => bar.offsetHeight;
    const width = () => surface.offsetHeight;
    return [{ zones, room, width, workspaces: all, roomy: () => width() <= room() }];
  }
  const partOf = (zone: HTMLElement) => zone.closest<HTMLElement>(".bar-preset-island") ?? zone;
  const holdsWorkspaces = (zone?: HTMLElement) => Boolean(zone?.querySelector(".bar-preset-workspaces"));
  const centre = zones.find((zone) => zone.matches(".bar-preset-centre"));
  const room = () => {
    const style = surface && getComputedStyle(surface);
    const length = style ? surface.offsetHeight - px(style.paddingTop) - px(style.paddingBottom) : bar.offsetHeight;
    return (length - (centre ? partOf(centre).offsetHeight : 0)) / 2 - (style ? px(style.rowGap) : EDGE);
  };
  return zones.filter((zone) => zone !== centre).map((zone) => {
    const width = () => partOf(zone).offsetHeight;
    const workspaces: Side["workspaces"] = holdsWorkspaces(zone) ? all : holdsWorkspaces(centre) ? (most) => all(most) / 2 : () => 0;
    return { zones: [zone], room, width, workspaces, roomy: () => width() <= room() + SPARE };
  });
}

function sidesOf(bar: HTMLElement, slots: WorkspaceSlot[], widths: SlotWidths): Side[] {
  const rail = isRail(bar);
  const rowGap = (row: Element | null) => row ? px(getComputedStyle(row)[rail ? "rowGap" : "columnGap"]) : 0;
  const nav = bar.querySelector(".bar-theme-sleeve .bar-workspace-row, .bar-preset-workspaces");
  const gap = rowGap(nav);
  const row = (items: number[]) => total(items) + gap * Math.max(0, items.length - 1);
  const drawn = (most: number) => {
    const visible = limitSlots(slots, most);
    return [...visible.map((slot) => widthOf(widths, slot)), ...(visible.length < slots.length ? [countWidth(widths, slots.length - visible.length, rail)] : [])];
  };
  const all = (most: number) => row(drawn(most));
  const half = (index: number) => (most: number) => row(splitSlots(drawn(most), true)[index]);
  const zoneIn = (name: string) => bar.querySelector<HTMLElement>(`.bar-preset-${name}`);
  const notched = bar.dataset.notch !== undefined;
  const surface = bar.querySelector<HTMLElement>(":scope > .bar-preset-surface");

  if (rail) return railSides(bar, surface, all);

  const beside = (zone: HTMLElement): Side["workspaces"] => {
    const own = zone.querySelector<HTMLElement>(".bar-preset-workspaces");
    if (own) return own.dataset.half === "left" ? half(0) : own.dataset.half === "right" ? half(1) : all;
    if (bar.querySelector(":scope > .bar-theme-sleeve")) {
      return (most) => {
        const halves = splitSlots(drawn(most), true);
        return Math.max(halves[0].length * SLEEVE_SLOT, ...halves.map(row));
      };
    }
    return surface?.querySelector(".bar-preset-centre .bar-preset-workspaces") ? (most) => all(most) / 2 : () => 0;
  };

  if (bar.dataset.length === "fit" && surface) {
    const middle = notched ? px(getComputedStyle(surface).gridTemplateColumns.split(" ")[1]) : 0;
    if (!notched) {
      const zones = [...surface.querySelectorAll<HTMLElement>(":scope > .bar-preset-zone")];
      const room = () => bar.offsetWidth - 2 * EDGE;
      const width = () => fullWidth(surface);
      return [{ zones, room, width, workspaces: all, roomy: () => width() <= room() }];
    }
    const style = getComputedStyle(surface);
    const offset = px(bar.style.getPropertyValue("--bar-camera-offset"));
    return (["start", "end"] as const).flatMap((name) => {
      const zone = zoneIn(name);
      if (!zone) return [];
      const start = name === "start";
      const look = getComputedStyle(zone);
      const room = () => bar.offsetWidth / 2 + (start ? offset : -offset) - middle / 2 - EDGE;
      const width = () => natural(zone) + px(look.marginLeft) + px(look.marginRight) + px(start ? style.paddingLeft : style.paddingRight);
      return [{ zones: [zone], room, width, workspaces: beside(zone), roomy: () => width() <= room() }];
    });
  }

  const flanks = [...bar.querySelectorAll<HTMLElement>(":scope > .bar-preset-flank")];
  const parts = flanks.length ? flanks : (["start", "end"] as const).flatMap((name) => {
    const zone = zoneIn(name);
    return zone ? [zone.closest<HTMLElement>(".bar-preset-island") ?? zone] : [];
  });
  return parts.map((part) => {
    const width = () => natural(part);
    return {
      zones: part.matches(".bar-preset-zone") ? [part] : [...part.querySelectorAll<HTMLElement>(".bar-preset-zone")],
      room: () => roomOf(part),
      width,
      workspaces: beside(part),
      roomy: () => width() <= widthIn(part) + SPARE,
    };
  });
}

function give(zones: HTMLElement[], count: number) {
  for (const zone of zones) without(zone, GIVES.slice(0, count));
}

function contentsOf({ zones }: Side) {
  return zones.flatMap((zone) => [...zone.children]).filter((part) => !part.matches(".bar-preset-workspaces")).map((part) => {
    const app = part.querySelector(":scope > .bar-front-app");
    return app && getComputedStyle(part).flexShrink !== "0" ? `app ${app.childElementCount}` : part.outerHTML;
  }).join();
}

function widenSleeve(bar: HTMLElement) {
  const rows = [...bar.querySelectorAll<HTMLElement>(":scope > .bar-theme-sleeve > .bar-workspace-row")];
  if (!rows.length) return;
  const span = `${Math.max(...rows.map((row) => {
    const items = [...row.children].filter((item): item is HTMLElement => item instanceof HTMLElement && !item.matches(".bar-leaving"));
    return total(items.map((item) => widthIn(item))) + px(getComputedStyle(row).columnGap) * Math.max(0, items.length - 1);
  }))}px`;
  if (bar.style.getPropertyValue("--sleeve-half") !== span) bar.style.setProperty("--sleeve-half", span);
}

function fit(bar: HTMLElement, { slots, most, onMost }: FlankShown) {
  if (!bar.offsetWidth) return;
  const widest = Math.min(SLOT_LIMIT, slots.length);
  const now = Math.min(most ?? widest, widest);
  const widths = learn(bar, limitSlots(slots, now));
  widenSleeve(bar);
  const sides = sidesOf(bar, slots, widths);
  const whole = now === widest && !bar.querySelector("[data-without]");
  if (whole && sides.every(({ roomy }) => roomy())) return;
  const before = fitted.get(bar);
  const measured = sides.map((side, index): Measured => {
    const past = before?.[index];
    const contents = contentsOf(side);
    if (past?.contents === contents && Math.abs(past.needs[past.given] + side.workspaces(now) - side.width()) <= SPARE) return past;
    give(side.zones, 0);
    return { contents, needs: [], given: 0 };
  });
  const flanks = sides.map((side, index): FlankSide => {
    const taken = side.workspaces(now);
    const { needs } = measured[index];
    return {
      room: side.room() + SPARE,
      workspaces: side.workspaces,
      needs: (count) => {
        if (needs[count] === undefined) {
          give(side.zones, count);
          needs[count] = side.width() - taken;
        }
        return needs[count];
      },
    };
  });
  const found = flankRoom(flanks, widest);
  sides.forEach((side, index) => {
    const given = found.given[index];
    give(side.zones, given);
    measured[index].given = given;
    measured[index].contents = contentsOf(side);
  });
  fitted.set(bar, measured);
  const next = found.most < widest ? found.most : undefined;
  if (next !== most) onMost(next);
}

function clear(bar: HTMLElement) {
  for (const zone of bar.querySelectorAll<HTMLElement>(".bar-preset-zone")) give([zone], 0);
  bar.style.removeProperty("--sleeve-half");
  known.delete(bar);
  fitted.delete(bar);
}

export const FlankRoom = memo(function FlankRoom(shown: FlankShown) {
  return <span ref={useRoom(shown, fit, clear, FIGURES)} hidden />;
});
