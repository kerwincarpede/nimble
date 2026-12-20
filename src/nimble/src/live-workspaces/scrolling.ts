import type { WorkspaceLayout } from "./api";
import { currentRule, newRule, ruleFor, type DisplayInfo, type DisplayRule, type Gaps, type TilingSettings } from "./tiling";

export type Peek = number | { left?: number; right?: number };
export type PeekSide = "left" | "right";
export type SidePlacement = "leading" | "edge" | "fit";
export type SharedEdge = "narrow" | "tuck";
export type MainZones = "whole" | "top-and-bottom" | "halves" | "main-and-two";
export type StripEnds = "space" | "wrap";
export type SingleWindow = "centre" | "fill";

export interface ScrollingSettings {
  peek?: Peek;
  sides?: SidePlacement;
  shared?: SharedEdge;
  zones?: MainZones;
  ends?: StripEnds;
  single?: SingleWindow;
  animate?: boolean;
  duration?: number;
  [field: string]: unknown;
}

export interface SideAmounts { left: number; right: number }

export interface Scrolling {
  peek: SideAmounts;
  sides: SidePlacement;
  shared: SharedEdge;
  zones: MainZones;
  ends: StripEnds;
  single: SingleWindow;
  animate: boolean;
  duration: number;
}

export const MOST_SHOWN = 40;
export const DEFAULT_SHOWN = 12;
export const DEFAULT_SCROLL_MS = 220;
export const WINDOWS_IN_MAIN: Record<MainZones, number> = { whole: 1, "top-and-bottom": 2, halves: 2, "main-and-two": 3 };
export const LAYOUT_ORDER: WorkspaceLayout[] = ["tiles", "split", "main-and-stack", "accordion", "scrolling", "zones", "float"];
/** Layout rows and the notice that shows every layout fit this many layouts in a row. */
export const LAYOUTS_PER_ROW = 4;
export const DEFAULT_CYCLE: WorkspaceLayout[] = ["tiles", "accordion", "scrolling", "zones"];

const LEAST_SHOWN = 8;
const LEAST_MAIN = 60;
const MAIN_SHARE = 0.64;

const bounded = (percent: number) => Math.max(0, Math.min(MOST_SHOWN, percent));

function resolvePeek(peek: Peek | undefined, fallback: SideAmounts): SideAmounts {
  if (typeof peek === "number") return { left: bounded(peek), right: bounded(peek) };
  return { left: bounded(peek?.left ?? fallback.left), right: bounded(peek?.right ?? fallback.right) };
}

export function scrollingSettings(tiling: TilingSettings | null): Scrolling {
  const saved = tiling?.scrolling ?? {};
  return {
    peek: resolvePeek(saved.peek, { left: DEFAULT_SHOWN, right: DEFAULT_SHOWN }),
    sides: saved.sides ?? "leading",
    shared: saved.shared ?? "narrow",
    zones: saved.zones ?? "whole",
    ends: saved.ends ?? "space",
    single: saved.single ?? "centre",
    animate: saved.animate ?? true,
    duration: saved.duration ?? DEFAULT_SCROLL_MS,
  };
}

export function ownPeekSetting(tiling: TilingSettings | null, display: DisplayInfo, displays: DisplayInfo[]): Peek | undefined {
  const rules = tiling?.displays ?? [];
  return rules[ruleFor(rules, display, displays)]?.scrolling?.peek;
}

export function ownPeek(tiling: TilingSettings | null, display: DisplayInfo, displays: DisplayInfo[]): Partial<SideAmounts> | null {
  const peek = ownPeekSetting(tiling, display, displays);
  if (peek === undefined) return null;
  return typeof peek === "number" ? { left: peek, right: peek } : peek;
}

export function scrollingFor(tiling: TilingSettings | null, display: DisplayInfo, displays: DisplayInfo[]): Scrolling {
  const everywhere = scrollingSettings(tiling);
  return { ...everywhere, peek: resolvePeek(ownPeek(tiling, display, displays) ?? undefined, everywhere.peek) };
}

export function saveScrolling(tiling: TilingSettings, change: Partial<ScrollingSettings>): TilingSettings {
  return { ...tiling, scrolling: { ...tiling.scrolling, ...change } };
}

export function setDisplayPeek(tiling: TilingSettings, display: DisplayInfo, displays: DisplayInfo[], side: PeekSide, value: number | null): TilingSettings {
  const own: Partial<SideAmounts> = { ...ownPeek(tiling, display, displays) };
  if (value === null) delete own[side];
  else own[side] = bounded(value);
  const peek = own.left === undefined && own.right === undefined ? null : own.left !== undefined && own.left === own.right ? own.left : own;
  return setOwnPeek(tiling, display, displays, peek);
}

export function setOwnPeek(tiling: TilingSettings, display: DisplayInfo, displays: DisplayInfo[], peek: Peek | null): TilingSettings {
  const rules = [...(tiling.displays ?? [])];
  const index = ruleFor(rules, display, displays);
  if (index < 0 && peek === null) return tiling;
  const rule: DisplayRule = index < 0 ? newRule(display, displays) : currentRule(rules[index], display, displays);
  const scrolling: NonNullable<DisplayRule["scrolling"]> = { ...rule.scrolling };
  if (peek === null) delete scrolling.peek;
  else scrolling.peek = peek;
  if (Object.keys(scrolling).length) rule.scrolling = scrolling;
  else delete rule.scrolling;
  if (Object.keys(rule).every((field) => field === "id" || field === "name")) rules.splice(index, index < 0 ? 0 : 1);
  else if (index < 0) rules.push(rule);
  else rules[index] = rule;
  if (rules.length) return { ...tiling, displays: rules };
  const others = { ...tiling };
  delete others.displays;
  return others;
}

export function clearDisplayPeek(tiling: TilingSettings, display: DisplayInfo, displays: DisplayInfo[]): TilingSettings {
  return setOwnPeek(tiling, display, displays, null);
}

export function layoutsInCycle(tiling: TilingSettings | null): WorkspaceLayout[] {
  const saved = tiling?.cycleLayouts;
  return saved ? LAYOUT_ORDER.filter((layout) => saved.includes(layout)) : DEFAULT_CYCLE;
}

export function setInCycle(tiling: TilingSettings, layout: WorkspaceLayout, include: boolean): TilingSettings {
  const now = layoutsInCycle(tiling);
  const next = LAYOUT_ORDER.filter((other) => other === layout ? include : now.includes(other));
  if (!next.length) return tiling;
  const others = { ...tiling };
  delete others.cycleLayouts;
  const isDefault = next.length === DEFAULT_CYCLE.length && next.every((other) => DEFAULT_CYCLE.includes(other));
  return isDefault ? others : { ...others, cycleLayouts: next };
}

export interface Frame { x: number; y: number; width: number; height: number }

export interface StripWindow extends Frame {
  group: number;
  window: number;
  distance: number;
  hidden: boolean;
}

export interface StripScene {
  area: { width: number; height: number };
  gaps: Gaps;
  scrolling: Scrolling;
  windows: number;
  centre: number;
  before?: boolean;
  after?: boolean;
}

interface Span { start: number; length: number }

export function groupsFor(windows: number, zones: MainZones): number {
  return Math.ceil(Math.max(0, windows) / WINDOWS_IN_MAIN[zones]);
}

function inZones(frame: Frame, zones: MainZones, count: number, gaps: Gaps): Frame[] {
  if (count <= 1) return [frame];
  const halfWidth = (frame.width - gaps.horizontal) / 2;
  const halfHeight = (frame.height - gaps.vertical) / 2;
  if (zones === "top-and-bottom") return [{ ...frame, height: halfHeight }, { ...frame, y: frame.y + halfHeight + gaps.vertical, height: halfHeight }];
  if (zones === "halves") return [{ ...frame, width: halfWidth }, { ...frame, x: frame.x + halfWidth + gaps.horizontal, width: halfWidth }];
  const main = (frame.width - gaps.horizontal) * MAIN_SHARE;
  const rest = { ...frame, x: frame.x + main + gaps.horizontal, width: frame.width - main - gaps.horizontal };
  return [{ ...frame, width: main }, ...(count === 2 ? [rest] : inZones(rest, "top-and-bottom", 2, gaps))];
}

function stacked(frame: Frame, count: number, portrait: boolean, gaps: Gaps): Frame[] {
  const gap = portrait ? gaps.horizontal : gaps.vertical;
  const length = ((portrait ? frame.width : frame.height) - gap * (count - 1)) / count;
  return Array.from({ length: count }, (_, index) => portrait
    ? { ...frame, x: frame.x + index * (length + gap), width: length }
    : { ...frame, y: frame.y + index * (length + gap), height: length });
}

export function stripWindows({ area, gaps, scrolling, windows, centre, before = false, after = false }: StripScene): StripWindow[] {
  const portrait = area.height > area.width;
  const size = portrait ? area.height : area.width;
  const gap = portrait ? gaps.vertical : gaps.horizontal;
  const [edgeStart, edgeEnd] = portrait ? [gaps.top, gaps.bottom] : [gaps.left, gaps.right];
  const each = WINDOWS_IN_MAIN[scrolling.zones];
  const groups = groupsFor(windows, scrolling.zones);
  const fill = groups === 1 && scrolling.single === "fill";
  const left = size * scrolling.peek.left / 100;
  const right = size * scrolling.peek.right / 100;
  let sideBefore = !fill && left > edgeStart + LEAST_SHOWN;
  let sideAfter = !fill && right > edgeEnd + LEAST_SHOWN;
  let start = sideBefore ? left + gap : edgeStart;
  let length = size - (sideAfter ? right + gap : edgeEnd) - start;
  if (length < LEAST_MAIN) {
    [sideBefore, sideAfter] = [false, false];
    start = edgeStart;
    length = size - edgeStart - edgeEnd;
  }
  const end = start + length;
  const lastEdge = size - edgeEnd;
  const on = ({ start: from, length: along }: Span): Frame => portrait
    ? { x: gaps.left, y: from, width: area.width - gaps.left - gaps.right, height: along }
    : { x: from, y: gaps.top, width: along, height: area.height - gaps.top - gaps.bottom };
  const spanOf = (distance: number): { span: Span; stack: boolean } => {
    if (distance < 0) {
      if (scrolling.sides === "fit") return { span: { start: edgeStart, length: start - gap - edgeStart }, stack: true };
      const natural = start - gap - length;
      const runsOff = scrolling.sides === "edge" && !portrait && !before;
      return { span: { start: runsOff ? natural : Math.max(natural, edgeStart), length }, stack: false };
    }
    const natural = end + gap;
    if (scrolling.sides === "fit") return { span: { start: natural, length: lastEdge - natural }, stack: true };
    if (after && scrolling.shared === "narrow") return { span: { start: natural, length: Math.min(lastEdge - natural, length) }, stack: true };
    return { span: { start: after ? Math.min(natural + length, lastEdge) - length : natural, length }, stack: false };
  };
  return Array.from({ length: groups }, (_, group) => {
    let distance = group - centre;
    if (scrolling.ends === "wrap" && groups > 2) {
      if (distance > groups / 2) distance -= groups;
      if (distance < -(groups - 1) / 2) distance += groups;
    }
    const first = group * each;
    const count = Math.min(each, windows - first);
    const beside = (distance === -1 && sideBefore) || (distance === 1 && sideAfter);
    const { span, stack } = beside ? spanOf(distance) : { span: { start, length }, stack: false };
    const frames = stack ? stacked(on(span), count, portrait, gaps) : inZones(on(span), scrolling.zones, count, gaps);
    return frames.map((frame, index) => ({ ...frame, group, window: first + index, distance, hidden: distance !== 0 && !beside }));
  }).flat();
}
