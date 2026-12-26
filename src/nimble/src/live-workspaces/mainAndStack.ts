import { currentRule, newRule, ruleFor, type DisplayInfo, type DisplayRule, type TilingSettings } from "./tiling";

export type MainSide = "auto" | "left" | "right" | "top" | "bottom" | "centre";
export type StackStyle = "tiles" | "accordion";
export type NewWindow = "stack" | "main";

export interface MainAndStackSettings {
  side?: MainSide;
  size?: number;
  stack?: StackStyle;
  newWindow?: NewWindow;
  [field: string]: unknown;
}

export interface MainAndStack {
  side: MainSide;
  size: number;
  stack: StackStyle;
  newWindow: NewWindow;
}

/** A display entry's own side and size. */
export type OwnMainAndStack = Partial<Pick<MainAndStack, "side" | "size">>;

export const DEFAULT_MAIN_SIZE = 60;
export const LEAST_MAIN_SIZE = 20;
export const MOST_MAIN_SIZE = 80;

export const MAIN_SIDES: { value: MainSide; label: string }[] = [
  { value: "auto", label: "Auto" }, { value: "left", label: "Left" }, { value: "right", label: "Right" },
  { value: "top", label: "Top" }, { value: "bottom", label: "Bottom" }, { value: "centre", label: "Centre" },
];

export const MAIN_SIZES = { min: LEAST_MAIN_SIZE, max: MOST_MAIN_SIZE };

export function boundedSize(size: number): number {
  return Math.min(MOST_MAIN_SIZE, Math.max(LEAST_MAIN_SIZE, Math.round(size)));
}

function saved(tiling: TilingSettings | null): MainAndStackSettings {
  return (tiling?.mainAndStack ?? {}) as MainAndStackSettings;
}

export function mainAndStackSettings(tiling: TilingSettings | null): MainAndStack {
  const settings = saved(tiling);
  return {
    side: settings.side ?? "auto",
    size: boundedSize(settings.size ?? DEFAULT_MAIN_SIZE),
    stack: settings.stack ?? "tiles",
    newWindow: settings.newWindow ?? "stack",
  };
}

export function saveMainAndStack(tiling: TilingSettings, change: Partial<MainAndStack>): TilingSettings {
  return { ...tiling, mainAndStack: { ...saved(tiling), ...change } };
}

export function ownMainAndStack(tiling: TilingSettings | null, display: DisplayInfo, displays: DisplayInfo[]): OwnMainAndStack {
  const rules = tiling?.displays ?? [];
  return ownFields(rules[ruleFor(rules, display, displays)]);
}

export function ownFields(rule: DisplayRule | undefined): OwnMainAndStack {
  const own = rule?.mainAndStack as OwnMainAndStack | undefined;
  return { ...(own?.side !== undefined && { side: own.side }), ...(own?.size !== undefined && { size: own.size }) };
}

export function mainAndStackFor(tiling: TilingSettings | null, display: DisplayInfo, displays: DisplayInfo[]): MainAndStack {
  const everywhere = mainAndStackSettings(tiling);
  const own = ownMainAndStack(tiling, display, displays);
  return { ...everywhere, side: own.side ?? everywhere.side, size: boundedSize(own.size ?? everywhere.size) };
}

/** Gives one display its own side or size, or returns it to the default with `null`. A rule left with only its match is removed. */
export function setDisplayMainAndStack<K extends keyof OwnMainAndStack>(
  tiling: TilingSettings, display: DisplayInfo, displays: DisplayInfo[], field: K, value: OwnMainAndStack[K] | null,
): TilingSettings {
  const rules = [...(tiling.displays ?? [])];
  const index = ruleFor(rules, display, displays);
  if (index < 0 && value === null) return tiling;
  const rule: DisplayRule = index < 0 ? newRule(display, displays) : currentRule(rules[index], display, displays);
  const own: Record<string, unknown> = { ...(rule.mainAndStack as Record<string, unknown> | undefined) };
  if (value === null) delete own[field];
  else own[field] = field === "size" ? boundedSize(value as number) : value;
  if (Object.keys(own).length) rule.mainAndStack = own;
  else delete rule.mainAndStack;
  if (Object.keys(rule).every((key) => key === "id" || key === "name")) rules.splice(index, index < 0 ? 0 : 1);
  else if (index < 0) rules.push(rule);
  else rules[index] = rule;
  if (rules.length) return { ...tiling, displays: rules };
  const others = { ...tiling };
  delete others.displays;
  return others;
}

export function clearDisplayMainAndStack(tiling: TilingSettings, display: DisplayInfo, displays: DisplayInfo[]): TilingSettings {
  return setDisplayMainAndStack(setDisplayMainAndStack(tiling, display, displays, "side", null), display, displays, "size", null);
}

export function ownMainAndStackText({ side, size }: OwnMainAndStack): string {
  const label = MAIN_SIDES.find(({ value }) => value === side)?.label;
  return ["In Main and stack", label && `side ${label}`, size !== undefined && `size ${boundedSize(size)}%`].filter(Boolean).join(", ");
}

/** The side a display of this shape uses: Auto is centre on a display at least twice as wide as tall, left on other landscape ones and top on portrait ones. */
export function resolveSide(side: MainSide, width: number, height: number): Exclude<MainSide, "auto"> {
  if (side !== "auto") return side;
  if (width >= height * 2) return "centre";
  return width >= height ? "left" : "top";
}

export interface Frame { x: number; y: number; width: number; height: number }

/** Where a sample of `windows` windows, one of them main, sits in `area`. The main window comes first. */
export function mainAndStackFrames(area: Frame, settings: Pick<MainAndStack, "side" | "size" | "stack">, windows: number, gap = 0): Frame[] {
  const side = resolveSide(settings.side, area.width, area.height);
  if (windows < 2) return [area];
  const across = side === "top" || side === "bottom";
  const length = across ? area.height : area.width;
  const share = boundedSize(settings.size) / 100;
  const stack = windows - 1;
  const piece = (start: number, size: number): Frame => across
    ? { x: area.x, y: area.y + start, width: area.width, height: size }
    : { x: area.x + start, y: area.y, width: size, height: area.height };
  const split = (region: Frame, count: number): Frame[] => Array.from({ length: count }, (_, index) => {
    if (settings.stack === "accordion") {
      const offset = (across ? region.width : region.height) * 0.08;
      return across
        ? { ...region, x: region.x + index * offset, width: region.width - offset * (count - 1) }
        : { ...region, y: region.y + index * offset, height: region.height - offset * (count - 1) };
    }
    if (across) {
      const each = (region.width - gap * (count - 1)) / count;
      return { ...region, x: region.x + index * (each + gap), width: each };
    }
    const each = (region.height - gap * (count - 1)) / count;
    return { ...region, y: region.y + index * (each + gap), height: each };
  });
  if (side === "centre" && stack > 1) {
    const main = (length - 2 * gap) * share;
    const each = (length - 2 * gap - main) / 2;
    const left = split(piece(0, each), Math.ceil(stack / 2));
    const right = split(piece(each + main + 2 * gap, each), Math.floor(stack / 2));
    const out = [piece(each + gap, main)];
    for (let index = 0; index < left.length; index += 1) {
      out.push(left[index]);
      if (right[index]) out.push(right[index]);
    }
    return out;
  }
  const main = (length - gap) * share;
  const rest = length - gap - main;
  const mainFirst = side !== "right" && side !== "bottom";
  return [
    piece(mainFirst ? 0 : rest + gap, main),
    ...split(piece(mainFirst ? main + gap : 0, rest), stack),
  ];
}
