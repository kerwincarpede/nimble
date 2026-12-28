import type { WorkspaceLayout } from "./api";
import type { ZoneLayout, ZoneSettings } from "./zones/presets";
import { displayLabel } from "./presentation";
import type { Peek, ScrollingSettings } from "./scrolling";
import type { MenuItem } from "../leader/types";

export type InnerGap = number | { horizontal?: number; vertical?: number };

export type Side = "top" | "bottom" | "left" | "right";
export const SIDES: Side[] = ["top", "bottom", "left", "right"];

export type OuterGap = number | Partial<Record<Side, number>>;

export type ShortcutValue = string | { run: string };

export type WorkspaceModifier = "Alt" | "Control" | "Super";

export interface WorkspaceLayer {
  enabled: boolean;
  modifier: WorkspaceModifier;
  items: MenuItem[];
}

export interface DisplayRule extends ZoneSettings {
  id?: string;
  name?: string;
  inner?: InnerGap;
  outer?: OuterGap;
  scrolling?: { peek?: Peek; [field: string]: unknown };
  [field: string]: unknown;
}

export type MoveDragModifier = "control-option" | "command-option" | "option" | "off";
export type DesktopMoveDragModifier = "off" | "alt" | "super" | "alt-shift";

export interface PointerSettings {
  moveDragModifier?: MoveDragModifier;
  desktopMoveDragModifier?: DesktopMoveDragModifier;
  swipes?: boolean;
  followsFocus?: FollowsFocus;
  focusFollows?: boolean;
  delay?: number;
}

export type Easing = "ease-out" | "ease-in-out" | "linear";

export type FollowsFocus = "off" | "display" | "window";

export interface TilingSettings extends ZoneSettings {
  zoneLayouts?: ZoneLayout[];
  zoneDragModifier?: "off" | "shift" | "control" | "command";
  desktopZoneDragModifier?: "off" | "shift" | "control" | "alt";
  pointer?: PointerSettings;
  gestures?: Record<string, ShortcutValue>;
  inner?: InnerGap;
  outer?: OuterGap;
  accordionPadding?: number;
  cycleLayouts?: WorkspaceLayout[];
  scrolling?: ScrollingSettings;
  animation?: { retile?: boolean; duration?: number; easing?: Easing; [field: string]: unknown };
  displays?: DisplayRule[];
  float?: unknown[];
  shortcuts?: { direct?: Record<string, ShortcutValue>; service?: Record<string, string>; workspaceLayer?: Partial<WorkspaceLayer>; [field: string]: unknown };
  hooks?: { deskChanged?: string; focusChanged?: string; [field: string]: unknown };
  [field: string]: unknown;
}

export const DEFAULT_INNER = 8;
export const DEFAULT_OUTER = 10;
export const DEFAULT_ACCORDION = 30;
export const DEFAULT_ANIMATION_MS = 180;
export const MAX_ANIMATION_MS = 500;

export interface Axes {
  horizontal: number;
  vertical: number;
}

export type Gaps = Axes & Record<Side, number>;

export interface DisplayInfo {
  id: string;
  name: string;
  otherIds?: string[];
  formerName?: string;
  primary?: boolean;
  builtIn?: boolean;
  workArea?: { x: number; y: number; width: number; height: number };
  availableArea?: DisplayInfo["workArea"];
  systemBottomInset?: number;
}

export function hasId(display: { id: string; otherIds?: string[] }, id: string | undefined): boolean {
  return id !== undefined && (display.id === id || !!display.otherIds?.includes(id));
}

export function allDisplays(connected: DisplayInfo[], known?: { id: string; name: string; otherIds?: string[] }[]): DisplayInfo[] {
  const ids = new Set(connected.map(({ id }) => id));
  return [...connected, ...(known ?? []).filter(({ id }) => !ids.has(id))];
}

export function innerAxes(inner: InnerGap | undefined, fallback: Axes = { horizontal: DEFAULT_INNER, vertical: DEFAULT_INNER }): Axes {
  if (typeof inner === "number") return { horizontal: Math.max(0, inner), vertical: Math.max(0, inner) };
  return {
    horizontal: Math.max(0, inner?.horizontal ?? fallback.horizontal),
    vertical: Math.max(0, inner?.vertical ?? fallback.vertical),
  };
}

export function outerSides(outer: OuterGap | undefined): Record<Side, number> {
  if (outer === undefined) return { top: DEFAULT_OUTER, bottom: DEFAULT_OUTER, left: DEFAULT_OUTER, right: DEFAULT_OUTER };
  if (typeof outer === "number") return { top: outer, bottom: outer, left: outer, right: outer };
  return { top: outer.top ?? 0, bottom: outer.bottom ?? 0, left: outer.left ?? 0, right: outer.right ?? 0 };
}

export function linked(gap: InnerGap | OuterGap | undefined): boolean {
  return gap === undefined || typeof gap === "number";
}

function withGap(settings: TilingSettings, key: "inner" | "outer", value: InnerGap | OuterGap | undefined): TilingSettings {
  const next = { ...settings };
  delete next[key];
  return value === undefined ? next : { ...next, [key]: value };
}

/** Sets one default gap; an empty field goes back to Nimble's default, and equal values are saved as one number. */
export function setDefaultGap(settings: TilingSettings, field: keyof Gaps, value: number | null): TilingSettings {
  const cleared = value === null;
  if (field === "horizontal" || field === "vertical") {
    const axes = { ...innerAxes(settings.inner), [field]: value ?? DEFAULT_INNER };
    const same = axes.horizontal === axes.vertical;
    return withGap(settings, "inner", same ? (cleared && axes.horizontal === DEFAULT_INNER ? undefined : axes.horizontal) : axes);
  }
  const sides = { ...outerSides(settings.outer), [field]: value ?? DEFAULT_OUTER };
  const same = SIDES.every((side) => sides[side] === sides.top);
  return withGap(settings, "outer", same ? (cleared && sides.top === DEFAULT_OUTER ? undefined : sides.top) : sides);
}

function savedUnderFormerName(rule: DisplayRule, { formerName }: DisplayInfo): boolean {
  return !!formerName && rule.id === undefined && rule.name !== undefined && displayLabel(rule.name) === displayLabel(formerName);
}

/** The rule to edit for a display, moved to its current name if it was saved under its former one. */
export function currentRule(rule: DisplayRule, display: DisplayInfo, displays: DisplayInfo[]): DisplayRule {
  if (!savedUnderFormerName(rule, display)) return { ...rule };
  const settings = { ...rule };
  delete settings.name;
  return { ...newRule(display, displays), ...settings };
}

export function ruleFor(rules: DisplayRule[], display: DisplayInfo, displays: DisplayInfo[]): number {
  const byId = rules.findIndex((rule) => rule.id === display.id);
  if (byId >= 0) return byId;
  const byOtherId = rules.findIndex((rule) => hasId(display, rule.id));
  if (byOtherId >= 0) return byOtherId;
  const label = displayLabel(display.name);
  if (!label) return -1;
  const exact = rules.findIndex((rule) => rule.id === undefined && rule.name !== undefined && displayLabel(rule.name) === label);
  if (exact >= 0) return displays.filter((other) => displayLabel(other.name) === label).length === 1 ? exact : -1;
  const former = rules.findIndex((rule) => savedUnderFormerName(rule, display));
  if (former >= 0) return former;
  return rules.findIndex((rule) => {
    if (rule.id !== undefined || !rule.name) return false;
    const wanted = displayLabel(rule.name);
    if (!wanted || displays.some((other) => displayLabel(other.name) === wanted)) return false;
    const matches = displays.filter((other) => displayLabel(other.name).includes(wanted));
    return matches.length === 1 && matches[0].id === display.id;
  });
}

export function findRule(rules: DisplayRule[], rule: DisplayRule, index: number): number {
  if (rule.id !== undefined) return rules.findIndex((other) => other.id === rule.id);
  if (rule.name !== undefined) return rules.findIndex((other) => other.id === undefined && other.name === rule.name);
  return rules[index] && rules[index].id === undefined && rules[index].name === undefined ? index : -1;
}

export function displayOf(rules: DisplayRule[], index: number, displays: DisplayInfo[]): DisplayInfo | undefined {
  return displays.find((display) => ruleFor(rules, display, displays) === index);
}

export function ownSides(outer: OuterGap | undefined): Partial<Record<Side, number>> {
  return typeof outer === "number" ? outerSides(outer) : { ...outer };
}

export function effectiveGaps(settings: TilingSettings, display: DisplayInfo | undefined, displays: DisplayInfo[]): Gaps {
  const rules = settings.displays ?? [];
  const rule = display ? rules[ruleFor(rules, display, displays)] : undefined;
  const global = innerAxes(settings.inner);
  const inner = rule?.inner === undefined ? global : innerAxes(rule.inner, global);
  const outer = outerSides(settings.outer);
  const sides = Object.fromEntries(SIDES.map((side) => [side, Math.max(0, ownSides(rule?.outer)[side] ?? outer[side])])) as Record<Side, number>;
  return { ...inner, ...sides };
}

export function bounded(first: number, second: number, length: number): [number, number] {
  const limit = Math.max(0, Math.floor(length / 2));
  const total = first + second;
  if (total <= limit) return [first, second];
  const scaled = Math.floor(first * limit / total);
  return [scaled, limit - scaled];
}

export function ownValues(rule: DisplayRule): Partial<Gaps> {
  const own: Partial<Gaps> = {};
  if (typeof rule.inner === "number") {
    own.horizontal = rule.inner;
    own.vertical = rule.inner;
  } else if (rule.inner) {
    if (rule.inner.horizontal !== undefined) own.horizontal = rule.inner.horizontal;
    if (rule.inner.vertical !== undefined) own.vertical = rule.inner.vertical;
  }
  const outer = ownSides(rule.outer);
  for (const side of SIDES) if (outer[side] !== undefined) own[side] = outer[side];
  return own;
}

export function setRuleValue(rule: DisplayRule, field: keyof Gaps, value: number | null): DisplayRule {
  const next: DisplayRule = { ...rule };
  if (field === "horizontal" || field === "vertical") {
    const wasNumber = typeof rule.inner === "number";
    const axes: { horizontal?: number; vertical?: number } = typeof rule.inner === "number"
      ? { horizontal: rule.inner, vertical: rule.inner }
      : { ...rule.inner };
    if (value === null) delete axes[field];
    else axes[field] = value;
    if (wasNumber && axes.horizontal !== undefined && axes.horizontal === axes.vertical) next.inner = axes.horizontal;
    else if (axes.horizontal === undefined && axes.vertical === undefined) delete next.inner;
    else next.inner = axes;
    return next;
  }
  const outer = ownSides(rule.outer);
  if (value === null) delete outer[field];
  else outer[field] = value;
  if (Object.keys(outer).length) next.outer = outer;
  else delete next.outer;
  return next;
}

export function newRule(display: DisplayInfo, displays: DisplayInfo[]): DisplayRule {
  const label = displayLabel(display.name);
  const shared = displays.some((other) => other.id !== display.id && displayLabel(other.name) === label);
  return shared || !label ? { id: display.id } : { name: display.name.trim() };
}

/** Gives one display its own layout, or returns it to the default with `null`. A rule left with only its match is removed. */
export function setDisplayLayout(settings: TilingSettings, display: DisplayInfo, displays: DisplayInfo[], layout: WorkspaceLayout | null): TilingSettings {
  const rules = [...(settings.displays ?? [])];
  const index = ruleFor(rules, display, displays);
  if (index < 0) {
    if (!layout) return settings;
    return { ...settings, displays: [...rules, { ...newRule(display, displays), layout }] };
  }
  const next = currentRule(rules[index], display, displays);
  if (layout) next.layout = layout;
  else delete next.layout;
  if (Object.keys(next).every((field) => field === "id" || field === "name")) rules.splice(index, 1);
  else rules[index] = next;
  if (rules.length) return { ...settings, displays: rules };
  const others = { ...settings };
  delete others.displays;
  return others;
}

export function setDisplayGap(settings: TilingSettings, display: DisplayInfo, displays: DisplayInfo[], field: keyof Gaps, value: number | null): TilingSettings {
  const rules = [...(settings.displays ?? [])];
  const index = ruleFor(rules, display, displays);
  if (index < 0) {
    if (value === null) return settings;
    return { ...settings, displays: [...rules, setRuleValue(newRule(display, displays), field, value)] };
  }
  const next = setRuleValue(currentRule(rules[index], display, displays), field, value);
  if (value === null && next.inner === undefined && next.outer === undefined) return clearDisplayGapsAt(settings, index);
  rules[index] = next;
  return { ...settings, displays: rules };
}

export function clearDisplayGaps(settings: TilingSettings, display: DisplayInfo, displays: DisplayInfo[]): TilingSettings {
  return clearDisplayGapsAt(settings, ruleFor(settings.displays ?? [], display, displays));
}

export function clearDisplayGapsAt(settings: TilingSettings, index: number): TilingSettings {
  const rules = [...(settings.displays ?? [])];
  const rule = rules[index];
  if (!rule || (rule.inner === undefined && rule.outer === undefined)) return settings;
  const next: DisplayRule = { ...rule };
  delete next.inner;
  delete next.outer;
  if (Object.keys(next).every((field) => field === "id" || field === "name")) rules.splice(index, 1);
  else rules[index] = next;
  if (rules.length) return { ...settings, displays: rules };
  const others = { ...settings };
  delete others.displays;
  return others;
}

export function restoreRule(settings: TilingSettings, rule: DisplayRule, fields: ("layout" | "inner" | "outer" | "scrolling" | "mainAndStack")[]): TilingSettings {
  const rules = [...(settings.displays ?? [])];
  const index = findRule(rules, rule, -1);
  const next: DisplayRule = index >= 0 ? { ...rules[index] } : { ...(rule.id !== undefined && { id: rule.id }), ...(rule.name !== undefined && { name: rule.name }) };
  for (const field of fields) {
    if (rule[field] === undefined) delete next[field];
    else Object.assign(next, { [field]: rule[field] });
  }
  if (index >= 0) rules[index] = next;
  else rules.push(next);
  return { ...settings, displays: rules };
}

export function hasOwnGaps(settings: TilingSettings | null, display: DisplayInfo, displays: DisplayInfo[]): boolean {
  const rules = settings?.displays ?? [];
  const index = ruleFor(rules, display, displays);
  return index >= 0 && Object.keys(ownValues(rules[index])).length > 0;
}

export function gapsText(gaps: Gaps): string {
  const between = gaps.horizontal === gaps.vertical ? `${gaps.horizontal}` : `${gaps.horizontal} side by side and ${gaps.vertical} stacked`;
  const edges = SIDES.every((side) => gaps[side] === gaps.top) ? `${gaps.top} around the edge` : SIDES.map((side) => `${gaps[side]} ${side}`).join(", ");
  return `${between} between · ${edges}`;
}

export const LAYOUT_CHOICES: { value: WorkspaceLayout; title: string; text: string }[] = [
  { value: "tiles", title: "Tiles", text: "Windows share the display side by side, or one above another in portrait." },
  { value: "split", title: "Split", text: "Each new window halves the one you are using." },
  { value: "main-and-stack", title: "Main and stack", text: "Large main windows sit beside a stack of the rest." },
  { value: "accordion", title: "Accordion", text: "Windows overlap, each offset so its edge stays in reach." },
  { value: "scrolling", title: "Scrolling", text: "One window in the centre. The others wait on each side." },
  { value: "zones", title: "Zones", text: "Windows fill numbered areas that keep their space when empty." },
  { value: "float", title: "Float", text: "Nimble leaves windows where you put them. Switching Workspaces still hides and shows them." },
];
