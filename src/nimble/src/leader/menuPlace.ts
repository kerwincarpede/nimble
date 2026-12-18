import type { MenuPlace } from "./menuSettings";
import { ROW_HEIGHT, ROWS_SHOWN } from "./pairs";

/** The panel's distance from the window's edges, which sit on the screen's. */
const EDGE = 24;
const POINTER_EDGE = 8;
/** What a message under the panel needs. */
const FEEDBACK_ROOM = 42;

const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(value, high));

export function panelSpot(
  canvas: { width: number; height: number },
  size: { width: number; height: number },
  place: MenuPlace,
  anchor: [number, number] | null,
): { left: number; top: number; origin: string; above: boolean } {
  const name = place.toLowerCase();
  const x = name.includes("left") ? 0 : name.includes("right") ? 1 : 0.5;
  const y = name.includes("top") ? 0 : name.includes("bottom") ? 1 : 0.5;
  const pointer = place === "pointer" && anchor ? { x: canvas.width * anchor[0], y: canvas.height * anchor[1] } : null;
  const edge = pointer ? POINTER_EDGE : EDGE;
  const at = pointer ?? { x: EDGE + (canvas.width - 2 * EDGE) * x, y: EDGE + (canvas.height - 2 * EDGE) * y };
  const left = clamp(at.x - size.width * x, Math.min(edge, (canvas.width - size.width) / 2), canvas.width - size.width - edge);
  const top = clamp(at.y - size.height * y, Math.min(edge, (canvas.height - size.height) / 2), canvas.height - size.height - edge);
  return {
    left,
    top,
    origin: pointer ? `${pointer.x - left}px ${pointer.y - top}px` : `${x * 100}% ${y * 100}%`,
    above: top + size.height + FEEDBACK_ROOM > canvas.height,
  };
}

function followScroll(panel: HTMLElement) {
  const keys = panel.querySelector<HTMLElement>(".long > .ov-keys");
  if (!keys) return;
  const rows = keys.querySelector(".ov-column")?.childElementCount ?? ROWS_SHOWN;
  const ratio = ROWS_SHOWN / rows;
  const moved = () => {
    panel.style.setProperty("--scroll", `${keys.scrollTop * ratio}px`);
    keys.toggleAttribute("data-end", keys.scrollTop + keys.clientHeight >= keys.scrollHeight - 1);
  };
  panel.style.setProperty("--thumb", `${ROWS_SHOWN * ROW_HEIGHT * ratio}px`);
  keys.onscroll = moved;
  moved();
}

/** Keeps the panel's chosen corner, edge or centre still as its size changes. */
export function placePanel(canvas: HTMLElement, panel: HTMLElement, place: MenuPlace, anchor: [number, number] | null) {
  const spot = panelSpot(
    { width: canvas.clientWidth, height: canvas.clientHeight },
    { width: panel.offsetWidth, height: panel.offsetHeight },
    place,
    anchor,
  );
  panel.style.left = `${spot.left}px`;
  panel.style.top = `${spot.top}px`;
  panel.style.transformOrigin = spot.origin;
  panel.toggleAttribute("data-above", spot.above);
  followScroll(panel);
}
