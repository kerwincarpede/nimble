import { useEffect, type RefObject } from "react";
import { barPartsPlace, type BarShape } from "./api";
import { animating } from "./glass";

/**
 * The surfaces a preset bar draws, one surface or its islands, and its
 * failure alert beside them. Monolith draws no surface, only its capsules
 * and the sleeve round the camera, so clicks in the gaps between them pass.
 * Halo's row reaches past its surface while details wider than it are open.
 */
const PARTS = ".bar-preset-surface, .bar-preset-island, .bar-preset-zone > .bar-cap, .bar-theme-sleeve, .bar-error, .halo-reach";

const MONOLITH = ".bar-preset[data-skin=monolith]";

/** Whether a candidate is drawn as a part of its own: a capsule on Monolith, or a surface or island elsewhere. */
function drawnAlone(element: Element): boolean {
  const surface = element.matches(".bar-preset-surface, .bar-preset-island");
  const capsule = !surface && element.matches(".bar-preset-zone > .bar-cap");
  if (!surface && !capsule) return true;
  return (element.closest(MONOLITH) !== null) === capsule;
}

/** What can change a part's size or bring a part in or out: the parts, and the zones that hold them. */
const WATCHED = `${PARTS}, .bar-preset-zone`;

/** Room kept round each part, in points, so its shadow edge and a hover lift still take clicks. */
const PAD = 2;

/** Which bars tell their window where they are drawn: a preset bar on any edge that leaves room beside it. */
export function partsKey(shape: Pick<BarShape, "side" | "length"> | undefined): string | null {
  if (!shape || shape.length === "full") return null;
  return `${shape.side}:${shape.length}`;
}

/**
 * Each drawn part's span along the bar in points, in order: `[left, right]`
 * across a top or bottom bar, or `[top, bottom]` down a rail on a side.
 */
export function drawnParts(root: HTMLElement, vertical = false): [number, number][] {
  const parts: [number, number][] = [];
  for (const element of root.querySelectorAll<HTMLElement>(PARTS)) {
    if (!drawnAlone(element)) continue;
    const box = element.getBoundingClientRect();
    if (box.width < 1 || box.height < 1) continue;
    const [start, end] = vertical ? [box.top, box.bottom] : [box.left, box.right];
    parts.push([Math.floor(start) - PAD, Math.ceil(end) + PAD]);
  }
  return parts.sort((a, b) => a[0] - b[0]);
}

const same = (a: [number, number][], b: [number, number][]) =>
  a.length === b.length && a.every(([left, right], index) => left === b[index][0] && right === b[index][1]);

/** Last parts sent from this window, so a bar that spans its edge only gives the row back once. */
let reported: [number, number][] = [];

/**
 * Tells the bar's window which parts are drawn, so a click in the empty row
 * beside a pill or between islands reaches the window beneath. It measures
 * once the bar has settled, and again only when a part changes size; it adds
 * no state and does nothing on a render that keeps the bar's shape.
 */
export function useDrawnParts(root: RefObject<HTMLElement | null>, key: string | null) {
  useEffect(() => {
    const element = root.current;
    const send = (parts: [number, number][]) => {
      if (same(parts, reported)) return;
      reported = parts;
      void barPartsPlace(parts).catch(() => {});
    };
    if (!element || !key) {
      send([]);
      return;
    }
    // A new shape always reports once, in case the window was set up afresh.
    reported = [[-1, -1]];
    let frame = 0;
    const measure = () => {
      frame = 0;
      if (animating(element, PARTS)) return;
      send(drawnParts(element, key.startsWith("left:") || key.startsWith("right:")));
    };
    const schedule = () => { if (!frame) frame = requestAnimationFrame(measure); };
    const resize = typeof ResizeObserver === "function" ? new ResizeObserver(schedule) : null;
    for (const part of element.querySelectorAll(WATCHED)) resize?.observe(part);
    element.addEventListener("animationend", schedule);
    window.addEventListener("resize", schedule);
    schedule();
    return () => {
      if (frame) cancelAnimationFrame(frame);
      resize?.disconnect();
      element.removeEventListener("animationend", schedule);
      window.removeEventListener("resize", schedule);
    };
  }, [root, key]);
}
