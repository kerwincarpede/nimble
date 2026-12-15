import { reducedMotion } from "../app/motion";
import { islandBody, islandPath, type IslandCorners, type IslandRow, type IslandSide } from "./notchPath";

/** The island's motion in milliseconds at the look's default speed, from the halo/expand prototype's timing table. */
export const ISLAND_MS = {
  open: 240,
  switch: 220,
  close: 200,
  closeDelay: 40,
  resize: 160,
  fadeOut: 70,
  fadeIn: 120,
  turn: 320,
} as const;

/** Content fades in this far through the morph, once the body is solid. */
const FADE_AT = 0.45;
/** How far content travels as it fades in. */
const RISE = 6;
/** The material turns solid over the first 30% of an open and back over the last 30% of a close. */
const MATERIAL = 0.3;
/** Details within this of the row's width join it as one slab. */
const SNAP = 20;
/** An opening body starts this share of its width, or at least a camera's width and a bit. */
const START_WIDTH = 0.62;
const DEFAULT_SPEED = 1.5;

const SPRING: Curve = [0.2, 1.25, 0.32, 1];
const QUINT: Curve = [0.23, 1, 0.32, 1];
const QUINT_CSS = "cubic-bezier(.23, 1, .32, 1)";

type Curve = [number, number, number, number];

export function bezier([x1, y1, x2, y2]: Curve): (x: number) => number {
  const cx = 3 * x1;
  const bx = 3 * (x2 - x1) - cx;
  const ax = 1 - cx - bx;
  const cy = 3 * y1;
  const by = 3 * (y2 - y1) - cy;
  const ay = 1 - cy - by;
  const along = (t: number) => ((ax * t + bx) * t + cx) * t;
  const slope = (t: number) => (3 * ax * t + 2 * bx) * t + cx;
  return (x) => {
    if (x <= 0) return 0;
    if (x >= 1) return 1;
    let t = x;
    for (let step = 0; step < 8; step += 1) {
      const error = along(t) - x;
      if (Math.abs(error) < 1e-5) break;
      const rate = slope(t);
      if (Math.abs(rate) < 1e-6) break;
      t -= error / rate;
    }
    t = Math.min(1, Math.max(0, t));
    return ((ay * t + by) * t + cy) * t;
  };
}

const springy = bezier(SPRING);
const quint = bezier(QUINT);

/** The island's pose: where the body spans along the bar, how far it reaches out, and how solid its material is, 0 for the row's glass and 1 for the details' opaque base. */
export interface Pose {
  start: number;
  end: number;
  depth: number;
  open: number;
}

/** The elements the island draws with, from BarFace. */
export interface IslandParts {
  shape: HTMLElement;
  fill: HTMLElement;
  rim: SVGPathElement;
  gradient: SVGLinearGradientElement;
  row: HTMLElement;
  body: HTMLElement;
  reach: HTMLElement;
}

interface Tween {
  frame: number;
  from: Pose;
  to: Pose;
  started: number;
  duration: number;
  ease: (x: number) => number;
}

const islands = new WeakMap<Element, Island>();

/** The island drawn in a Halo bar, if `element` is in one. */
export function islandOf(element: Element | null | undefined): Island | null {
  const bar = element?.closest(".workspace-bar");
  return (bar && islands.get(bar)) ?? null;
}

const near = (a: number, b: number) => Math.abs(a - b) < 0.5;
const samePose = (a: Pose, b: Pose) => near(a.start, b.start) && near(a.end, b.end) && near(a.depth, b.depth) && Math.abs(a.open - b.open) < 0.01;

function translation(element: HTMLElement): [number, number] {
  const transform = getComputedStyle(element).transform;
  const values = /^matrix(3d)?\((.*)\)$/.exec(transform ?? "")?.[2].split(",").map(Number);
  if (!values) return [0, 0];
  return values.length === 16 ? [values[12] || 0, values[13] || 0] : [values[4] || 0, values[5] || 0];
}

function sideOf(bar: HTMLElement): IslandSide {
  const side = bar.dataset.side;
  return side === "bottom" || side === "left" || side === "right" ? side : "top";
}

const px = (value: string) => Number.parseFloat(value) || 0;

/**
 * One outline for a Halo island and the details it holds. The row stays
 * put; the body grows out of it, switches between panels without closing
 * and shrinks back into it, all in one requestAnimationFrame loop that stops
 * once the shape has settled. Every duration follows the look's motion
 * speed, and reduced motion sets each pose at once.
 */
export class Island {
  private readonly bar: HTMLElement;
  private readonly parts: IslandParts;
  private row: IslandRow | null = null;
  private pose: Pose = { start: 0, end: 0, depth: 0, open: 0 };
  private target: Pose | null = null;
  private tween: Tween | null = null;
  private turning = 0;
  private angle = 45;
  private box = { width: 0, height: 0 };
  private waiters: (() => void)[] = [];
  private host: HTMLElement | null = null;
  private shown = false;
  private closing: Promise<void> | null = null;

  constructor(bar: HTMLElement, parts: IslandParts) {
    this.bar = bar;
    this.parts = parts;
    islands.set(bar, this);
  }

  detach() {
    if (islands.get(this.bar) === this) islands.delete(this.bar);
    this.stop();
    if (this.turning) cancelAnimationFrame(this.turning);
    this.turning = 0;
    this.flush();
  }

  /** Whether details are showing, or on their way. */
  get open(): boolean {
    return this.shown;
  }

  /** The middle of the row along the bar, in the bar's points, for centring the details. */
  centre(): number | null {
    const row = this.measure();
    return row ? (row.start + row.end) / 2 : null;
  }

  /** Measures the row again, as when it changed size, and redraws the current pose round it. */
  refresh() {
    const before = this.row;
    this.measure();
    if (!this.row) return;
    if (!this.shown && !this.tween) this.pose = this.closedPose(this.pose);
    if (!before || before.start !== this.row.start || before.end !== this.row.end || before.edge !== this.row.edge) this.draw();
  }

  /** Grows the island round `host`'s details: opens, switches from the last details or fits a change in size. */
  present(host: HTMLElement) {
    const row = this.measure();
    if (!row) return;
    const to = this.poseFor(row, host);
    const switching = this.shown && !this.closing && host !== this.host;
    const opening = !this.shown || this.closing !== null;
    this.host = host;
    this.shown = true;
    this.closing = null;
    if (!opening && !switching) {
      if (this.target && samePose(this.target, to)) return;
      this.move(to, ISLAND_MS.resize, quint);
      return;
    }
    const fast = this.instant();
    if (opening && this.pose.depth < 0.5) {
      const camera = px(getComputedStyle(this.bar).getPropertyValue("--bar-camera-width"));
      const least = row.flare > 0 ? camera + 28 : 120;
      const width = Math.min(row.end - row.start, Math.max(least, (to.end - to.start) * START_WIDTH));
      const middle = (to.start + to.end) / 2;
      this.pose = { ...this.pose, start: middle - width / 2, end: middle + width / 2, depth: 0 };
    }
    const duration = opening ? ISLAND_MS.open : ISLAND_MS.switch;
    const content = host.querySelector<HTMLElement>(".bar-panel-body");
    if (content && typeof content.getAnimations === "function") for (const running of content.getAnimations()) running.cancel();
    if (!fast) this.fadeIn(host, duration);
    this.move(to, duration, opening ? springy : quint);
  }

  /** The details in `host` are going: on a switch their content fades out over the new; the shape waits for what comes next. */
  leave(host: HTMLElement) {
    if (host !== this.host) return;
    this.host = null;
    if (!this.shown || this.closing || this.instant() || typeof host.animate !== "function") return;
    const ghost = host.cloneNode(true) as HTMLElement;
    ghost.removeAttribute("role");
    ghost.removeAttribute("aria-labelledby");
    for (const named of ghost.querySelectorAll("[id]")) named.removeAttribute("id");
    ghost.setAttribute("aria-hidden", "true");
    ghost.inert = true;
    ghost.classList.add("halo-ghost");
    host.parentElement?.append(ghost);
    ghost.scrollTop = host.scrollTop;
    const fade = ghost.animate([{ opacity: 1 }, { opacity: 0 }], { duration: ISLAND_MS.fadeOut * this.speed(), fill: "forwards" });
    const remove = () => ghost.remove();
    fade.finished.then(remove, remove);
  }

  /** The bar closed its details without asking the island first: shrink back into the row. */
  release() {
    if (!this.shown || this.closing) return;
    this.shown = false;
    this.host = null;
    this.move(this.closedPose(this.pose), ISLAND_MS.close, quint);
  }

  /** Fades the details' content, then shrinks the body back into the row; resolves once the shape has settled, so the window can shrink after it. */
  close(): Promise<void> {
    if (this.closing) return this.closing;
    if (!this.shown) return Promise.resolve();
    const host = this.host;
    this.shown = false;
    const to = this.closedPose(this.pose);
    if (this.instant()) {
      this.move(to, 0, quint);
      return Promise.resolve();
    }
    const speed = this.speed();
    const content = host?.querySelector<HTMLElement>(".bar-panel-body");
    if (content && typeof content.animate === "function") {
      content.animate([{ opacity: getComputedStyle(content).opacity }, { opacity: 0 }], { duration: ISLAND_MS.fadeOut * speed, fill: "forwards" });
    }
    const closing = new Promise<void>((resolve) => {
      window.setTimeout(() => {
        if (this.closing !== closing) {
          resolve();
          return;
        }
        this.move(to, ISLAND_MS.close, quint);
        void this.settled().then(resolve);
      }, ISLAND_MS.closeDelay * speed);
    });
    this.closing = closing;
    void closing.then(() => { if (this.closing === closing) this.closing = null; });
    return closing;
  }

  /** Resolves once no morph is running. */
  settled(): Promise<void> {
    if (!this.tween) return Promise.resolve();
    return new Promise((resolve) => this.waiters.push(resolve));
  }

  /** Turns the rim's gradient once round, as a Workspace switch does. */
  turnRim() {
    if (this.instant()) return;
    if (this.turning) cancelAnimationFrame(this.turning);
    const started = performance.now();
    const duration = ISLAND_MS.turn;
    const step = (now: number) => {
      const x = Math.min(1, (now - started) / duration);
      this.angle = 45 + 360 * quint(x);
      this.paintGradient();
      this.turning = x < 1 ? requestAnimationFrame(step) : 0;
      if (x >= 1) this.angle = 45;
    };
    this.turning = requestAnimationFrame(step);
  }

  private instant() {
    return reducedMotion() || typeof requestAnimationFrame !== "function";
  }

  private speed() {
    return (px(getComputedStyle(this.bar).getPropertyValue("--motion-speed")) || DEFAULT_SPEED) / DEFAULT_SPEED;
  }

  private corners(row: IslandRow): IslandCorners {
    return row.flare > 0 ? { row: 14, open: 24, fillet: 14 } : { row: row.radius, open: 22, fillet: 14 };
  }

  private measure(): IslandRow | null {
    const surface = this.bar.querySelector<HTMLElement>(":scope > .bar-preset-surface");
    if (!surface) return null;
    const side = sideOf(this.bar);
    const [dx, dy] = translation(surface);
    const x = surface.offsetLeft + dx;
    const y = surface.offsetTop + dy;
    const width = surface.offsetWidth;
    const height = surface.offsetHeight;
    const across = side === "top" || side === "bottom";
    const notch = this.bar.hasAttribute("data-notch");
    this.row = {
      side,
      start: across ? x : y,
      end: across ? x + width : y + height,
      edge: side === "top" ? y : side === "bottom" ? y + height : side === "left" ? x : x + width,
      thickness: across ? height : width,
      radius: notch ? 0 : px(getComputedStyle(surface).borderTopLeftRadius) || px(getComputedStyle(this.bar).getPropertyValue("--preset-radius")),
      flare: notch ? 10 : 0,
    };
    this.paintRow();
    return this.row;
  }

  private poseFor(row: IslandRow, host: HTMLElement): Pose {
    const across = row.side === "top" || row.side === "bottom";
    const start = across ? host.offsetLeft : host.offsetTop;
    const length = across ? host.offsetWidth : host.offsetHeight;
    const depth = across ? host.offsetHeight : host.offsetWidth;
    const span = islandBody(row, { start, end: start + length }, SNAP);
    return { ...span, depth, open: 1 };
  }

  private closedPose(pose: Pose): Pose {
    const row = this.row;
    if (!row) return { ...pose, depth: 0, open: 0 };
    const length = row.end - row.start;
    const width = Math.min(length, Math.max(0, pose.end - pose.start) * START_WIDTH);
    const middle = Math.min(row.end - width / 2, Math.max(row.start + width / 2, (pose.start + pose.end) / 2));
    return { start: middle - width / 2, end: middle + width / 2, depth: 0, open: 0 };
  }

  private fadeIn(host: HTMLElement, duration: number) {
    const content = host.querySelector<HTMLElement>(".bar-panel-body");
    if (!content || typeof content.animate !== "function") return;
    const side = this.row?.side ?? "top";
    const shift = side === "top" ? `0 ${-RISE}px` : side === "bottom" ? `0 ${RISE}px` : side === "left" ? `${-RISE}px 0` : `${RISE}px 0`;
    const speed = this.speed();
    content.animate([{ opacity: 0, translate: shift }, { opacity: 1, translate: "0 0" }], {
      duration: ISLAND_MS.fadeIn * speed,
      delay: duration * FADE_AT * speed,
      easing: QUINT_CSS,
      fill: "backwards",
    });
  }

  private move(to: Pose, duration: number, ease: (x: number) => number) {
    this.stop();
    this.target = to;
    const ms = duration * this.speed();
    if (ms <= 0 || this.instant()) {
      this.pose = { ...to };
      this.draw();
      this.reach(to);
      this.finish();
      return;
    }
    const from = { ...this.pose };
    this.reach(from, to);
    const tween: Tween = { frame: 0, from, to, started: performance.now(), duration: ms, ease };
    const step = (now: number) => {
      const x = Math.min(1, Math.max(0, (now - tween.started) / tween.duration));
      const e = tween.ease(x);
      const solid = to.open >= from.open ? Math.min(1, x / MATERIAL) : Math.max(0, (x - 1 + MATERIAL) / MATERIAL);
      this.pose = {
        start: from.start + (to.start - from.start) * e,
        end: from.end + (to.end - from.end) * e,
        depth: Math.max(0, from.depth + (to.depth - from.depth) * e),
        open: from.open + (to.open - from.open) * solid,
      };
      this.draw();
      if (x < 1) {
        tween.frame = requestAnimationFrame(step);
        return;
      }
      this.tween = null;
      this.reach(to);
      this.finish();
    };
    tween.frame = requestAnimationFrame(step);
    this.tween = tween;
    this.draw();
  }

  private stop() {
    if (this.tween) cancelAnimationFrame(this.tween.frame);
    this.tween = null;
  }

  private finish() {
    if (!this.tween) this.flush();
  }

  private flush() {
    const waiting = this.waiters;
    this.waiters = [];
    for (const resolve of waiting) resolve();
  }

  private draw() {
    const row = this.row;
    if (!row) return;
    const { shape, fill, rim, body } = this.parts;
    const outline = islandPath(row, this.pose, this.corners(row), true);
    const { box } = outline;
    shape.style.left = `${box.x}px`;
    shape.style.top = `${box.y}px`;
    shape.style.width = `${box.width}px`;
    shape.style.height = `${box.height}px`;
    shape.style.setProperty("--island-open", this.pose.open.toFixed(3));
    fill.style.clipPath = `path("${outline.fill}")`;
    rim.setAttribute("d", outline.rim);
    this.box = { width: box.width, height: box.height };
    this.paintGradient();
    const { depth, start, end } = this.pose;
    body.hidden = depth < 1;
    if (depth >= 1) {
      const across = row.side === "top" || row.side === "bottom";
      const out = row.side === "top" || row.side === "left" ? row.edge + row.thickness : row.edge - row.thickness - depth;
      const [x, y, width, height] = across ? [start, out, end - start, depth] : [out, start, depth, end - start];
      body.style.left = `${x - box.x}px`;
      body.style.top = `${y - box.y}px`;
      body.style.width = `${width}px`;
      body.style.height = `${height}px`;
      body.style.borderRadius = `${outline.corner}px`;
    }
    this.placeRow(box);
  }

  private paintRow() {
    const row = this.row;
    if (!row) return;
    const flat = row.flare > 0;
    const corner = flat ? 14 : row.radius;
    const radius = !flat ? `${corner}px`
      : row.side === "top" ? `0 0 ${corner}px ${corner}px`
      : row.side === "bottom" ? `${corner}px ${corner}px 0 0`
      : row.side === "left" ? `0 ${corner}px ${corner}px 0` : `${corner}px 0 0 ${corner}px`;
    this.parts.row.style.borderRadius = radius;
  }

  private placeRow(box: { x: number; y: number }) {
    const row = this.row;
    if (!row) return;
    const across = row.side === "top" || row.side === "bottom";
    const inner = row.side === "top" || row.side === "left" ? row.edge : row.edge - row.thickness;
    const [x, y, width, height] = across
      ? [row.start, inner, row.end - row.start, row.thickness]
      : [inner, row.start, row.thickness, row.end - row.start];
    const style = this.parts.row.style;
    style.left = `${x - box.x}px`;
    style.top = `${y - box.y}px`;
    style.width = `${width}px`;
    style.height = `${height}px`;
  }

  /** Marks how far along the bar the row reaches while details wider than it are open, so its window takes clicks there. */
  private reach(...poses: Pose[]) {
    const row = this.row;
    const element = this.parts.reach;
    if (!row) return;
    const start = Math.min(row.start, ...poses.filter((pose) => pose.depth > 0 || pose.open > 0).map((pose) => pose.start));
    const end = Math.max(row.end, ...poses.filter((pose) => pose.depth > 0 || pose.open > 0).map((pose) => pose.end));
    const wider = start < row.start - 0.5 || end > row.end + 0.5;
    element.hidden = !wider;
    if (!wider) return;
    const across = row.side === "top" || row.side === "bottom";
    const inner = row.side === "top" || row.side === "left" ? row.edge : row.edge - row.thickness;
    const [x, y, width, height] = across ? [start, inner, end - start, row.thickness] : [inner, start, row.thickness, end - start];
    element.style.left = `${x}px`;
    element.style.top = `${y}px`;
    element.style.width = `${width}px`;
    element.style.height = `${height}px`;
  }

  /** The rim's gradient as CSS would draw `linear-gradient(<angle>)` over the outline's box. */
  private paintGradient() {
    const { width, height } = this.box;
    const radians = (this.angle * Math.PI) / 180;
    const [dx, dy] = [Math.sin(radians), -Math.cos(radians)];
    const half = (Math.abs(width * dx) + Math.abs(height * dy)) / 2;
    const [cx, cy] = [width / 2, height / 2];
    const gradient = this.parts.gradient;
    gradient.setAttribute("x1", (cx - dx * half).toFixed(2));
    gradient.setAttribute("y1", (cy - dy * half).toFixed(2));
    gradient.setAttribute("x2", (cx + dx * half).toFixed(2));
    gradient.setAttribute("y2", (cy + dy * half).toFixed(2));
  }
}
