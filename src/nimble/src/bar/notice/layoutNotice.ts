import type { WorkspaceLayout } from "../../live-workspaces/api";
import type { LayoutNoticeSettings, LayoutNoticeStyle } from "../api";

export const DEFAULT_LAYOUT_NOTICE: LayoutNoticeSettings = { enabled: true, style: "drop", stayMs: 1200 };
export const NOTICE_STAYS = [800, 1200, 1800] as const;

const OPEN_MS = 187;
const CLOSE_MS = 140;
const CAMERA_CLEARANCE = 16;
const FLARE = 9;
const BODY_HEIGHT = { drop: 36, all: 62 } as const;
const ROW_HEIGHT = 32;

export function noticeTiming(speed: number): { open: number; close: number } {
  return { open: Math.round(OPEN_MS * speed), close: Math.round(CLOSE_MS * speed) };
}

type Box = readonly [x: number, y: number, width: number, height: number];

export const MINI = { width: 32, height: 21 } as const;

const MINI_WINDOWS: Record<WorkspaceLayout, readonly [Box, Box, Box]> = {
  tiles: [[0, 0, 15, 21], [17, 0, 15, 9.5], [17, 11.5, 15, 9.5]],
  accordion: [[10, 0, 22, 21], [5, 0, 22, 21], [0, 0, 22, 21]],
  zones: [[2, 2, 5.6, 17], [13.2, 2, 5.6, 17], [24.4, 2, 5.6, 17]],
};

export function miniClip(layout: WorkspaceLayout, index: number, edge = false): string {
  const [x, y, width, height] = MINI_WINDOWS[layout][index];
  const grow = edge && layout === "accordion" ? 1.5 : 0;
  const radius = (layout === "zones" ? 1.2 : 2.5) + grow;
  const inset = [y, MINI.width - x - width, MINI.height - y - height, x].map((side) => `${+(side - grow).toFixed(2)}px`);
  return `inset(${inset.join(" ")} round ${radius}px)`;
}

export interface NoticeSpace {
  cameraWidth: number;
  cameraHeight: number;
  centre: { width: number; bottom: number; numbers: number } | null;
  black: boolean;
  corner: number;
}

export type NoticeJoin = "hang" | "stem" | "slab" | "row";

export interface NoticeShape {
  join: NoticeJoin;
  top: number;
  width: number;
  height: number;
  bodyTop: number;
  from: { width: number; height: number };
}

export function noticeShape(style: LayoutNoticeStyle, need: number, space: NoticeSpace): NoticeShape {
  const { cameraWidth, cameraHeight, centre, black, corner } = space;
  const clear = cameraWidth ? cameraWidth + CAMERA_CLEARANCE : 0;
  const edge = centre?.bottom ?? cameraHeight;
  if (style === "bar") {
    const height = edge || ROW_HEIGHT;
    return { join: "row", top: 0, width: Math.max(need, centre?.numbers ?? 0, clear), height, bodyTop: 0, from: { width: cameraWidth, height } };
  }
  const body = BODY_HEIGHT[style];
  if (centre && black && need + 2 * (FLARE + corner) <= centre.width) {
    return { join: "hang", top: edge, width: need, height: body, bodyTop: 0, from: { width: need * 0.8, height: 0 } };
  }
  const grown = { top: 0, height: edge + body, bodyTop: edge };
  if (centre && !black && need <= clear) {
    return { ...grown, join: "stem", width: clear, from: { width: cameraWidth, height: edge } };
  }
  const width = Math.max(need, centre?.width ?? clear);
  return { ...grown, join: "slab", width, from: { width: centre?.width ?? (cameraWidth || need * 0.8), height: edge } };
}
