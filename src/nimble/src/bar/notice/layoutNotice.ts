import type { WorkspaceLayout } from "../../live-workspaces/api";
import { LAYOUT_ORDER } from "../../live-workspaces/scrolling";
import type { LayoutNotice, LayoutNoticeSettings, LayoutNoticeStyle } from "../api";
import type { NotchOutline } from "../notchPath";

export const DEFAULT_LAYOUT_NOTICE: LayoutNoticeSettings = { enabled: true, style: "drop", stayMs: 1200 };

const OPEN_MS = 187;
const CLOSE_MS = 140;
const CAMERA_CLEARANCE = 16;
const HANG_FLARE = 9;
const CORNER = { drop: 13, all: 18 } as const;
const DROP_HEIGHT = 36;
const CHOICE_HEIGHT = 50;
const CHOICES_PADDING = 12;
const CHOICE_WIDTH = 100;
const ROUND_CORNER = 10;
const CHOICES_SIDES = 40;
const ROW_HEIGHT = 32;

export function noticeLayouts({ layout, cycle }: Pick<LayoutNotice, "layout" | "cycle">): WorkspaceLayout[] {
  return LAYOUT_ORDER.filter((choice) => choice === layout || cycle.includes(choice));
}

export function choiceWidth(layouts: number, room: number): number {
  return room ? Math.min(CHOICE_WIDTH, Math.floor((room - CHOICES_SIDES) / layouts)) : CHOICE_WIDTH;
}

export function noticeBodyHeight(style: Exclude<LayoutNoticeStyle, "bar">): number {
  return style === "drop" ? DROP_HEIGHT : CHOICE_HEIGHT + CHOICES_PADDING;
}

/** Where the marker sits over the layout at `index` in the notice that shows every layout. */
export function markerAt(index: number): string {
  return `translateX(${index * 100}%)`;
}

export function noticeTiming(speed: number): { open: number; close: number } {
  return { open: Math.round(OPEN_MS * speed), close: Math.round(CLOSE_MS * speed) };
}

export function noticeMiddle(middle: number, width: number, room: number): number {
  return width >= room ? room / 2 : Math.max(width / 2, Math.min(room - width / 2, middle));
}

const cutOff = (part: Element) => part.scrollWidth - part.clientWidth;

export function noticeWords(label: HTMLElement): number {
  const parts = label.closest("[data-sent]") ? [...label.children] : [];
  return parts.reduce((width, part) => width + cutOff(part), label.scrollWidth) + 1;
}

type Box = readonly [x: number, y: number, width: number, height: number];

export const MINI = { width: 32, height: 21 } as const;

const OVERLAPS: readonly WorkspaceLayout[] = ["accordion", "scrolling"];

const MINI_WINDOWS: Record<WorkspaceLayout, readonly [Box, Box, Box]> = {
  tiles: [[0, 0, 15, 21], [17, 0, 15, 9.5], [17, 11.5, 15, 9.5]],
  split: [[0, 0, 15, 21], [17, 0, 15, 9.5], [17, 11.5, 6.5, 9.5]],
  "main-and-stack": [[0, 0, 19, 21], [21, 0, 11, 9.5], [21, 11.5, 11, 9.5]],
  accordion: [[10, 0, 22, 21], [5, 0, 22, 21], [0, 0, 22, 21]],
  scrolling: [[5, 0, 22, 21], [28.5, 0, 22, 21], [0, 0, 22, 21]],
  zones: [[2, 2, 5.6, 17], [13.2, 2, 5.6, 17], [24.4, 2, 5.6, 17]],
  float: [[1, 3, 13, 11], [9, 9, 13, 11], [19, 1, 12, 10]],
};

export function miniClip(layout: WorkspaceLayout, index: number, edge = false): string {
  const [x, y, width, height] = MINI_WINDOWS[layout][index];
  const grow = edge && OVERLAPS.includes(layout) ? 1.5 : 0;
  const radius = (layout === "zones" ? 1.2 : 2.5) + grow;
  const inset = [y, MINI.width - x - width, MINI.height - y - height, x].map((side) => `${+(side - grow).toFixed(2)}px`);
  return `inset(${inset.join(" ")} round var(--notice-pane-r, ${radius}px))`;
}

export interface NoticeSpace {
  cameraWidth: number;
  cameraHeight: number;
  centre: { width: number; bottom: number; numbers: number } | null;
  black: boolean;
  corner: number;
  flare: number;
}

export type NoticeJoin = "hang" | "stem" | "slab" | "row";

export interface NoticeShape extends NotchOutline {
  join: NoticeJoin;
  top: number;
  bodyTop: number;
  from: NotchOutline;
}

export function noticeShape(style: LayoutNoticeStyle, need: number, space: NoticeSpace): NoticeShape {
  const { cameraWidth, cameraHeight, centre, black, corner, flare } = space;
  const clear = cameraWidth ? cameraWidth + CAMERA_CLEARANCE : 0;
  const fromFlare = centre && black ? flare : 0;
  const edge = centre?.bottom ?? cameraHeight;
  if (style === "bar") {
    const height = edge || ROW_HEIGHT;
    const width = Math.max(need, centre?.numbers ?? 0, clear);
    return {
      join: "row", top: 0, width, height, corner, flare, bodyTop: 0,
      from: { width: cameraWidth, height, corner, flare: fromFlare },
    };
  }
  const body = noticeBodyHeight(style);
  const round = corner < ROUND_CORNER ? corner : CORNER[style];
  if (centre && black && need + 2 * (HANG_FLARE + corner) <= centre.width) {
    return {
      join: "hang", top: edge, width: need, height: body, corner: round, flare: flare ? HANG_FLARE : 0, bodyTop: 0,
      from: { width: need * 0.8, height: 0, corner: 0, flare: 0 },
    };
  }
  const grown = { top: 0, height: edge + body, corner: round, bodyTop: edge };
  if (centre && !black && need <= clear) {
    return { ...grown, join: "stem", width: clear, flare: 0, from: { width: cameraWidth, height: edge, corner: round, flare: 0 } };
  }
  const width = Math.max(need, centre?.width ?? clear);
  return {
    ...grown, join: "slab", width, flare,
    from: {
      width: centre?.width ?? (cameraWidth || need * 0.8), height: edge,
      corner: centre && black ? corner : round, flare: fromFlare,
    },
  };
}
