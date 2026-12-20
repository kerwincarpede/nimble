import type { LayoutNoticeStyle } from "../api";
import { noticeBodyHeight } from "./layoutNotice";

const GAP = 6;
const CARD_RADIUS = 18;
const NUMBER_EDGE = 1;
const BAR_INSET = 3;

export interface IslandSpan {
  left: number;
  right: number;
}

export interface IslandNoticeSpace {
  bar: { width: number; height: number };
  edge: "top" | "bottom";
  inset: { near: number; far: number };
  margin: number;
  workspaces: IslandSpan;
  island: IslandSpan;
  camera: { middle: number; width: number } | null;
}

export interface IslandNoticeShape {
  middle: number;
  width: number;
  height: number;
  offset: number;
  radius: number;
  closed: string;
  opened: string;
}

const clip = (top: number, side: number, bottom: number, radius: number) =>
  `inset(${top}px ${side}px ${bottom}px round ${radius}px)`;

function within(middle: number, width: number, { bar, margin }: IslandNoticeSpace) {
  const half = width / 2;
  const least = margin + half;
  return Math.max(least, Math.min(middle, bar.width - margin - half));
}

export function islandNotice(style: LayoutNoticeStyle, need: number, space: IslandNoticeSpace, rows = 1): IslandNoticeShape {
  const { workspaces, island, inset, camera, edge } = space;
  const thickness = inset.far - inset.near;
  if (style === "bar") {
    const margin = camera ? 0 : BAR_INSET;
    const height = thickness - 2 * margin;
    const radius = height / 2;
    const spread = camera
      ? 2 * Math.max(camera.middle - island.left, island.right - camera.middle)
      : workspaces.right - workspaces.left + 2 * NUMBER_EDGE;
    const width = Math.max(need, spread);
    const beside = Math.max(island.left + width / 2, Math.min((workspaces.left + workspaces.right) / 2, island.right - width / 2));
    const middle = camera?.middle ?? within(beside, width, space);
    return {
      middle, width, height, offset: inset.near + margin, radius,
      closed: clip(0, width / 2, 0, radius), opened: clip(0, 0, 0, radius),
    };
  }
  const height = noticeBodyHeight(style, rows);
  const radius = Math.min(CARD_RADIUS, height / 2);
  const middle = within(camera?.middle ?? (workspaces.left + workspaces.right) / 2, need, space);
  const squeezed = need * 0.1;
  return {
    middle, width: need, height, offset: inset.far + GAP, radius,
    closed: edge === "top" ? clip(0, squeezed, height, radius) : clip(height, squeezed, 0, radius),
    opened: clip(0, 0, 0, radius),
  };
}
