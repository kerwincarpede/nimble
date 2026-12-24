import type { ThemeId } from "../bar/themes/themes";
import type { MenuItem } from "./types";
import type { MenuMotion, MenuPlace } from "./menuSettings";

export const EASE = "cubic-bezier(.22,.76,.18,1)";
export const FOLD = "cubic-bezier(.4,0,.1,1)";
const SPRING = "cubic-bezier(.24,1.16,.4,1)";
const CUT = "cubic-bezier(.2,0,0,1)";

const CALM_MS = 90;
const PRESS_MS = 58;
const RISE = 40;

const OPENINGS: Record<ThemeId, [number, string]> = {
  monolith: [172, "translateY(-5px)"],
  ember: [158, "translateY(4px)"],
  halo: [194, "scale(.97)"],
  capsule: [212, "scale(.95)"],
  overdrive: [120, "translateX(-6px)"],
  orchid: [196, "translateY(6px)"],
  folio: [150, "translateY(-4px)"],
  transit: [190, "translateX(-8px)"],
  tide: [204, "translateY(6px)"],
};

export function themeCurve(skin: ThemeId): string {
  return skin === "capsule" ? SPRING : skin === "overdrive" ? CUT : EASE;
}

export function opening(skin: ThemeId, place: MenuPlace, anchorX = 0.5): { ms: number; from: string; curve: string } {
  const [ms, move] = OPENINGS[skin];
  const from = skin === "ember" && (place === "left" || place === "right") ? "translateX(-9px)" : move;
  const right = /right/i.test(place) || (place === "pointer" && anchorX > 0.5);
  return { ms, from: right ? from.replace("translateX(-", "translateX(") : from, curve: themeCurve(skin) };
}

/** Plays one move, or the Calm fade that stands in for it. Off plays nothing. */
export function play(element: Element | null | undefined, motion: MenuMotion, frames: Keyframe[], ms: number, delay = 0, curve = EASE): Animation | undefined {
  if (!element || motion === "off" || typeof element.animate !== "function") return undefined;
  if (motion === "calm") {
    const leaving = frames[frames.length - 1].opacity === 0;
    return element.animate(leaving ? [{ opacity: 1 }, { opacity: 0 }] : [{ opacity: 0.45 }, { opacity: 1 }], { duration: CALM_MS, easing: curve, fill: leaving ? "both" : "backwards" });
  }
  return element.animate(frames, { duration: ms, delay, easing: curve, fill: frames[frames.length - 1].opacity === 0 ? "both" : "backwards" });
}

export function openMenu(panel: HTMLElement, skin: ThemeId, motion: MenuMotion, place: MenuPlace, anchorX: number | undefined, waiting: boolean, rows: boolean) {
  // A menu that has left keeps its last frame, so a new one starts clean.
  if (typeof panel.getAnimations === "function") for (const animation of panel.getAnimations()) animation.cancel();
  const { ms, from, curve } = opening(skin, place, anchorX);
  if (skin !== "overdrive" || motion === "calm") play(panel, motion, [{ opacity: 0.75 }, { opacity: 1 }], ms);
  if (motion === "lively") play(panel, motion, [{ transform: from }, { transform: "none" }], ms, 0, curve);
  if (waiting) return;
  lightRim(panel, motion);
  if (rows) revealRows(panel, skin, motion);
}

function lightRim(panel: HTMLElement, motion: MenuMotion) {
  play(panel.querySelector(".ov-rim"), motion, [{ opacity: 0 }, { opacity: 1 }], 160, 40);
}

const ROW_STEP_MS = 10;
const ROW_CEILING_MS = 56;

/** Both columns' rows arrive together, 10 ms after the row above. */
export function rowDelay(row: number): number {
  return Math.min(ROW_CEILING_MS, row * ROW_STEP_MS);
}

function revealRows(panel: HTMLElement, skin: ThemeId, motion: MenuMotion) {
  const hard = skin === "overdrive";
  panel.querySelectorAll(".ov-column").forEach((column, side) => {
    const from = hard ? "translateX(-2px)" : skin === "orchid" ? `translateX(${side ? -4 : 4}px)` : "translateY(-3px)";
    column.querySelectorAll(".ov-tile").forEach((tile, row) => {
      play(tile, motion, [{ transform: from, opacity: hard ? 1 : 0.68 }, { transform: "none", opacity: 1 }], hard ? 90 : 132, rowDelay(row), hard ? CUT : EASE);
    });
  });
}

export function revealHelp(panel: HTMLElement, skin: ThemeId, motion: MenuMotion) {
  lightRim(panel, motion);
  play(panel, motion, [{ opacity: 0.45 }, { opacity: 1 }], 128);
  revealRows(panel, skin, motion);
}

export interface Bounds {
  left: string;
  top: string;
  width: string;
  height: string;
}

export function boundsOf({ offsetLeft, offsetTop, offsetWidth, offsetHeight }: HTMLElement): Bounds {
  return { left: `${offsetLeft}px`, top: `${offsetTop}px`, width: `${offsetWidth}px`, height: `${offsetHeight}px` };
}

const resizes = new WeakMap<HTMLElement, Animation>();

export function resizing(panel: HTMLElement): boolean {
  return resizes.get(panel)?.playState === "running";
}

export function stopResize(panel: HTMLElement) {
  resizes.get(panel)?.cancel();
}

/** One surface changes size around its anchor while the new keys slide in. */
export function changeMenu(panel: HTMLElement, skin: ThemeId, motion: MenuMotion, previous: Bounds | null, deeper: boolean) {
  if (previous && motion === "lively") {
    const resize = play(panel, motion, [{ ...previous, overflow: "clip" }, { ...boundsOf(panel), overflow: "clip" }], 140, 0, themeCurve(skin));
    if (resize) resizes.set(panel, resize);
  }
  for (const part of panel.querySelectorAll(".ov-keys, .ov-crumbs")) {
    play(part, motion, [{ opacity: 0.6, transform: `translateX(${deeper ? 12 : -12}px)` }, { opacity: 1, transform: "none" }], 166);
  }
}

export function shake(feedback: Element | null, motion: MenuMotion) {
  if (motion === "lively") play(feedback, motion, [0, -3, 2, -1, 0].map((x) => ({ transform: `translateX(${x}px)` })), 190);
}

/** How a menu leaves: closed, after a key, or rising to the Bench run it started. */
export type Leaving = "close" | "fire" | "handoff";

export function leavingFor(item: MenuItem | undefined): Leaving {
  if (item?.type === "workspace") return item.mode === "restore" ? "fire" : "handoff";
  return item?.type === "bench" && item.run === "back" ? "handoff" : "fire";
}

/** How long the menu stays before its window can go. */
export function leaveMs(skin: ThemeId, motion: MenuMotion, leaving: Leaving): number {
  if (motion === "off") return 0;
  if (motion === "calm") return CALM_MS;
  return (leaving === "close" ? 0 : PRESS_MS) + (skin === "overdrive" ? 80 : 122);
}

export function closeMenu(panel: HTMLElement, skin: ThemeId, motion: MenuMotion, leaving: Leaving) {
  const hard = skin === "overdrive";
  const transform = leaving === "close" ? "scale(.97)"
    : leaving === "fire" ? "translateY(-9px) scale(.97)"
    : `translateY(-${Math.min(RISE, Math.max(0, panel.offsetTop))}px) scale(.94)`;
  if (leaving !== "close" && motion === "lively") {
    play(panel.querySelector(".ov-tile.pressed"), motion, [{ opacity: 1 }, { opacity: 0.62 }, { opacity: 1 }], 104);
  }
  play(panel, motion, [{ opacity: 1, transform: "none" }, { opacity: 0, transform }], hard ? 80 : 122, leaving === "close" ? 0 : PRESS_MS, hard ? CUT : FOLD);
}
