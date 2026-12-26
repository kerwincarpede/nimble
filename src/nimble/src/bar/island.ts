import { onReducedMotion, reducedMotion, reducedMotionQuery } from "../app/motion";
import { islandBody, islandPath, type IslandCorners, type IslandRow, type IslandSide } from "./notchPath";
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
const FADE_AT = 0.45;
const RISE = 6;
const MATERIAL = 0.3;
const SNAP = 20;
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
export interface Pose {
  start: number;
  end: number;
  depth: number;
  open: number;
}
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

let measured = 0;

export function nextMeasure(): number {
  measured += 1;
  return measured;
}

export function growsIsland(display: { preset?: { skin?: string } | null; shape?: { length: string } | null }): boolean {
  return display.preset?.skin === "halo" && Boolean(display.shape) && display.shape?.length !== "islands";
}
export function islandOf(element: Element | null | undefined): Island | null {
  const bar = element?.closest(".workspace-bar");
  return (bar && islands.get(bar)) ?? null;
}

const near = (a: number, b: number) => Math.abs(a - b) < 0.5;
const samePose = (a: Pose, b: Pose) => near(a.start, b.start) && near(a.end, b.end) && near(a.depth, b.depth) && Math.abs(a.open - b.open) < 0.01;

function translation(transform: string): [number, number] {
  const values = /^matrix(3d)?\((.*)\)$/.exec(transform ?? "")?.[2].split(",").map(Number);
  if (!values) return [0, 0];
  return values.length === 16 ? [values[12] || 0, values[13] || 0] : [values[4] || 0, values[5] || 0];
}

function sideOf(bar: HTMLElement): IslandSide {
  const side = bar.dataset.side;
  return side === "bottom" || side === "left" || side === "right" ? side : "top";
}

const px = (value: string) => Number.parseFloat(value) || 0;

export type IslandReport = (session: number, rects: DrawnRect[]) => void;

export type DrawnRect = [x: number, y: number, width: number, height: number];

export class Island {
  private readonly bar: HTMLElement;
  private readonly parts: IslandParts;
  private readonly report: IslandReport;
  private row: IslandRow | null = null;
  private pose: Pose = { start: 0, end: 0, depth: 0, open: 0 };
  private target: Pose | null = null;
  private tween: Tween | null = null;
  private turning = 0;
  private angle = 45;
  private box = { width: 0, height: 0 };
  private lastGradient = { width: -1, height: -1, angle: Number.NaN };
  private lastShape = { x: Number.NaN, y: Number.NaN, width: Number.NaN, height: Number.NaN, open: "" };
  private lastRow = { x: Number.NaN, y: Number.NaN, width: Number.NaN, height: Number.NaN };
  private lastRowRadius = "";
  private surface: HTMLElement | null = null;
  private waiters: (() => void)[] = [];
  private host: HTMLElement | null = null;
  private session = 0;
  private shown = false;
  private closing: { host: HTMLElement | null; done: Promise<boolean>; timer: number; finish: (done: boolean) => void } | null = null;
  private ghost: HTMLElement | null = null;
  private ghostAt: [number, number] = [0, 0];
  private readonly motion: MediaQueryList | null;
  private readonly settleNow = () => { if (reducedMotion(this.motion)) this.jump(); };
  private readonly ignoreMotion: () => void;

  constructor(bar: HTMLElement, parts: IslandParts, report: IslandReport = () => {}) {
    this.bar = bar;
    this.parts = parts;
    this.report = report;
    islands.set(bar, this);
    this.motion = reducedMotionQuery();
    this.ignoreMotion = onReducedMotion(this.settleNow, this.motion);
  }

  detach() {
    if (islands.get(this.bar) === this) islands.delete(this.bar);
    this.ignoreMotion();
    this.stop();
    if (this.turning) cancelAnimationFrame(this.turning);
    this.turning = 0;
    this.ghost?.remove();
    this.flush();
  }

  get open(): boolean {
    return this.shown;
  }

  closingFor(host: HTMLElement): boolean {
    return this.closing !== null && this.closing.host === host;
  }

  private surfaceElement(): HTMLElement | null {
    if (this.surface?.isConnected && this.surface.parentElement === this.bar) return this.surface;
    this.surface = this.bar.querySelector<HTMLElement>(":scope > .bar-preset-surface");
    return this.surface;
  }

  /**
   * Where details of this length start along the row so they sit under the
   * reading that opened them, kept within the row when they fit. Without a
   * reading they sit under the row's middle.
   */
  startUnder(reading: Element | null | undefined, length: number): number | null {
    const row = this.measure();
    if (!row) return null;
    const surface = this.surfaceElement();
    let middle = (row.start + row.end) / 2;
    if (reading?.isConnected && surface) {
      const across = row.side === "top" || row.side === "bottom";
      const box = reading.getBoundingClientRect();
      const base = surface.getBoundingClientRect();
      middle = row.start + (across ? box.left + box.width / 2 - base.left : box.top + box.height / 2 - base.top);
    }
    const start = middle - length / 2;
    return length <= row.end - row.start ? Math.min(row.end - length, Math.max(row.start, start)) : start;
  }

  refresh() {
    const before = this.row;
    this.measure();
    if (!this.row) return;
    if (!this.shown && !this.tween) this.pose = this.closedPose(this.pose);
    if (!before || before.start !== this.row.start || before.end !== this.row.end || before.edge !== this.row.edge) this.draw();
  }

  present(host: HTMLElement, session: number) {
    if (this.closingFor(host)) return;
    const row = this.measure();
    if (!row) return;
    const to = this.poseFor(row, host);
    const interrupted = this.closing !== null;
    const switching = this.shown && !interrupted && host !== this.host;
    const opening = !this.shown || interrupted;
    if (interrupted) this.cancelClose();
    this.host = host;
    this.session = session;
    this.shown = true;
    if (!opening && !switching) {
      if (this.target && samePose(this.target, to)) return;
      this.move(to, ISLAND_MS.resize, quint);
      return;
    }
    const instant = this.instant();
    const needsBarStyle = (opening && this.pose.depth < 0.5) || !instant;
    const look = needsBarStyle ? getComputedStyle(this.bar) : null;
    if (opening && this.pose.depth < 0.5) {
      const camera = px(look!.getPropertyValue("--bar-camera-width"));
      const least = row.flare > 0 ? camera + 28 : 120;
      const width = Math.min(row.end - row.start, Math.max(least, (to.end - to.start) * START_WIDTH));
      const middle = (to.start + to.end) / 2;
      this.pose = { ...this.pose, start: middle - width / 2, end: middle + width / 2, depth: 0 };
    }
    const duration = opening ? ISLAND_MS.open : ISLAND_MS.switch;
    const content = host.querySelector<HTMLElement>(".bar-panel-body");
    if (content && typeof content.getAnimations === "function") for (const running of content.getAnimations()) running.cancel();
    if (instant) {
      this.move(to, 0, opening ? springy : quint, 1);
      return;
    }
    const speed = this.speed(look!);
    this.fadeIn(host, duration, speed);
    this.move(to, duration, opening ? springy : quint, speed);
  }

  leave(host: HTMLElement) {
    if (host !== this.host) return;
    this.host = null;
    if (!this.shown || this.closing || this.instant() || typeof host.animate !== "function") return;
    const content = host.querySelector<HTMLElement>(".bar-panel-body");
    const look = content ? getComputedStyle(content) : null;
    const opacity = look ? Number.parseFloat(look.opacity) : 1;
    if (!content || !(opacity > 0.05)) return;
    const ghost = host.cloneNode(true) as HTMLElement;
    ghost.removeAttribute("role");
    ghost.removeAttribute("aria-labelledby");
    for (const named of ghost.querySelectorAll("[id]")) named.removeAttribute("id");
    ghost.setAttribute("aria-hidden", "true");
    ghost.inert = true;
    ghost.classList.add("halo-ghost");
    const copy = ghost.querySelector<HTMLElement>(".bar-panel-body");
    if (copy) {
      copy.style.opacity = String(opacity);
      if (look?.translate && look.translate !== "none") copy.style.translate = look.translate;
    }
    this.ghost?.remove();
    this.ghost = ghost;
    host.parentElement?.append(ghost);
    ghost.scrollTop = host.scrollTop;
    this.ghostAt = [ghost.offsetLeft, ghost.offsetTop];
    this.clipGhost();
    const fade = ghost.animate([{ opacity: 1 }, { opacity: 0 }], { duration: ISLAND_MS.fadeOut * this.speed(), fill: "forwards" });
    const remove = () => {
      ghost.remove();
      if (this.ghost === ghost) this.ghost = null;
    };
    fade.finished.then(remove, remove);
  }

  release(): Promise<void> {
    if (this.closing) return this.closing.done.then(() => {});
    if (!this.shown) return this.settled();
    this.shown = false;
    this.host = null;
    this.move(this.closedPose(this.pose), ISLAND_MS.close, quint);
    return this.settled();
  }

  close(): Promise<boolean> {
    if (this.closing) return this.closing.done;
    if (!this.shown) return Promise.resolve(true);
    const host = this.host;
    this.shown = false;
    const to = this.closedPose(this.pose);
    if (this.instant()) {
      this.move(to, 0, quint);
      return Promise.resolve(true);
    }
    const speed = this.speed();
    const content = host?.querySelector<HTMLElement>(".bar-panel-body");
    if (content && typeof content.animate === "function") {
      content.animate([{ opacity: getComputedStyle(content).opacity }, { opacity: 0 }], { duration: ISLAND_MS.fadeOut * speed, fill: "forwards" });
    }
    let finish: (done: boolean) => void = () => {};
    const done = new Promise<boolean>((resolve) => { finish = resolve; });
    const closing = { host, done, timer: 0, finish };
    closing.timer = window.setTimeout(() => {
      if (this.closing !== closing) return;
      this.move(to, ISLAND_MS.close, quint);
      void this.settled().then(() => {
        if (this.closing !== closing) return;
        this.closing = null;
        finish(true);
      });
    }, ISLAND_MS.closeDelay * speed);
    this.closing = closing;
    return done;
  }

  settled(): Promise<void> {
    if (!this.tween) return Promise.resolve();
    return new Promise((resolve) => this.waiters.push(resolve));
  }

  turnRim() {
    if (this.instant()) return;
    if (this.turning) cancelAnimationFrame(this.turning);
    const started = performance.now();
    const duration = ISLAND_MS.turn * this.speed();
    const step = (now: number) => {
      const x = Math.min(1, (now - started) / duration);
      this.angle = 45 + 360 * quint(x);
      this.paintGradient();
      this.turning = x < 1 ? requestAnimationFrame(step) : 0;
      if (x >= 1) this.angle = 45;
    };
    this.turning = requestAnimationFrame(step);
  }

  private cancelClose() {
    const closing = this.closing;
    if (!closing) return;
    this.closing = null;
    window.clearTimeout(closing.timer);
    closing.finish(false);
  }

  private jump() {
    if (this.turning) cancelAnimationFrame(this.turning);
    this.turning = 0;
    this.angle = 45;
    for (const element of [this.host?.querySelector<HTMLElement>(".bar-panel-body"), this.ghost]) {
      if (element && typeof element.getAnimations === "function") for (const running of element.getAnimations()) running.finish();
    }
    const closing = this.closing;
    if (closing) {
      window.clearTimeout(closing.timer);
      this.closing = null;
      this.move(this.closedPose(this.pose), 0, quint);
      closing.finish(true);
      return;
    }
    if (this.target) this.move(this.target, 0, quint);
    this.paintGradient();
  }

  private instant() {
    return reducedMotion(this.motion) || typeof requestAnimationFrame !== "function";
  }

  private speed(look = getComputedStyle(this.bar)) {
    return (px(look.getPropertyValue("--motion-speed")) || DEFAULT_SPEED) / DEFAULT_SPEED;
  }

  private corners(row: IslandRow): IslandCorners {
    return row.flare > 0 ? { row: 14, open: 24, fillet: 14 } : { row: row.radius, open: 22, fillet: 14 };
  }

  private measure(): IslandRow | null {
    const surface = this.surfaceElement();
    if (!surface) return null;
    const side = sideOf(this.bar);
    const look = getComputedStyle(surface);
    const [dx, dy] = translation(look.transform);
    const x = surface.offsetLeft + dx;
    const y = surface.offsetTop + dy;
    const width = surface.offsetWidth;
    const height = surface.offsetHeight;
    const across = side === "top" || side === "bottom";
    const notch = this.bar.hasAttribute("data-notch");
    let radius = 0;
    if (!notch) {
      radius = px(look.borderTopLeftRadius);
      if (!radius) {
        const inline = this.bar.style.getPropertyValue("--preset-radius");
        radius = inline ? px(inline) : px(getComputedStyle(this.bar).getPropertyValue("--preset-radius"));
      }
    }
    this.row = {
      side,
      start: across ? x : y,
      end: across ? x + width : y + height,
      edge: side === "top" ? y : side === "bottom" ? y + height : side === "left" ? x : x + width,
      thickness: across ? height : width,
      radius,
      flare: notch ? 10 : 0,
    };
    if (this.ghost) this.ghostAt = [this.ghost.offsetLeft, this.ghost.offsetTop];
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
    const shut = pose.end - pose.start < 0.5;
    const width = Math.min(length, (shut ? length : pose.end - pose.start) * START_WIDTH);
    const middle = shut ? (row.start + row.end) / 2
      : Math.min(row.end - width / 2, Math.max(row.start + width / 2, (pose.start + pose.end) / 2));
    return { start: middle - width / 2, end: middle + width / 2, depth: 0, open: 0 };
  }

  private fadeIn(host: HTMLElement, duration: number, speed: number) {
    const content = host.querySelector<HTMLElement>(".bar-panel-body");
    if (!content || typeof content.animate !== "function") return;
    const side = this.row?.side ?? "top";
    const shift = side === "top" ? `0 ${-RISE}px` : side === "bottom" ? `0 ${RISE}px` : side === "left" ? `${-RISE}px 0` : `${RISE}px 0`;
    content.animate([{ opacity: 0, translate: shift }, { opacity: 1, translate: "0 0" }], {
      duration: ISLAND_MS.fadeIn * speed,
      delay: duration * FADE_AT * speed,
      easing: QUINT_CSS,
      fill: "backwards",
    });
  }

  private move(to: Pose, duration: number, ease: (x: number) => number, speed?: number) {
    this.stop();
    this.target = to;
    if (duration <= 0 || this.instant()) {
      this.pose = { ...to };
      this.draw();
      this.reach(to);
      this.tell([to]);
      this.finish();
      return;
    }
    const ms = duration * (speed ?? this.speed());
    if (ms <= 0) {
      this.pose = { ...to };
      this.draw();
      this.reach(to);
      this.tell([to]);
      this.finish();
      return;
    }
    const from = { ...this.pose };
    this.reach(from, to);
    this.tell([from, to]);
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
      this.tell([to]);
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
    const corners = this.corners(row);
    const outline = islandPath(row, this.pose, corners, true);
    const { box } = outline;
    const open = this.pose.open.toFixed(3);
    const prev = this.lastShape;
    if (prev.x !== box.x) {
      shape.style.left = `${box.x}px`;
      prev.x = box.x;
    }
    if (prev.y !== box.y) {
      shape.style.top = `${box.y}px`;
      prev.y = box.y;
    }
    if (prev.width !== box.width) {
      shape.style.width = `${box.width}px`;
      prev.width = box.width;
    }
    if (prev.height !== box.height) {
      shape.style.height = `${box.height}px`;
      prev.height = box.height;
    }
    if (prev.open !== open) {
      shape.style.setProperty("--island-open", open);
      prev.open = open;
    }
    fill.style.clipPath = `path("${outline.fill}")`;
    rim.setAttribute("d", outline.rim);
    this.box = { width: box.width, height: box.height };
    this.paintGradient();
    const { depth, start, end } = this.pose;
    const hideBody = depth < 1;
    if (body.hidden !== hideBody) body.hidden = hideBody;
    if (!hideBody) {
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
    this.clipGhost(corners);
  }

  private clipGhost(corners?: IslandCorners) {
    const ghost = this.ghost;
    const row = this.row;
    if (!ghost || !row) return;
    ghost.style.clipPath = `path("${islandPath(row, this.pose, corners ?? this.corners(row), false, this.ghostAt, false).fill}")`;
  }

  private tell(poses: Pose[]) {
    const row = this.row;
    if (!row || !this.session) return;
    const origin = this.bar.getBoundingClientRect();
    const across = row.side === "top" || row.side === "bottom";
    const rects: DrawnRect[] = [];
    const add = (along0: number, along1: number, out0: number, out1: number) => {
      if (along1 - along0 < 0.5 || out1 - out0 < 0.5) return;
      const [x0, x1, y0, y1] = across ? [along0, along1, out0, out1] : [out0, out1, along0, along1];
      rects.push([origin.left + x0, origin.top + y0, x1 - x0, y1 - y0]);
    };
    const moving = poses.length > 1;
    for (const pose of poses) {
      if (pose.depth < 0.5) continue;
      const pad = moving ? 3 + 0.03 * Math.max(pose.depth, pose.end - pose.start) : 0;
      const inner = row.side === "top" || row.side === "left" ? row.edge + row.thickness : row.edge - row.thickness;
      const outward = row.side === "top" || row.side === "left" ? 1 : -1;
      const reach = pose.depth + pad;
      const span = (a: number, b: number): [number, number] => [Math.min(a, b), Math.max(a, b)];
      add(pose.start - pad, pose.end + pad, ...span(inner, inner + outward * reach));
      const fillet = Math.min(14, pose.depth / 2);
      const left = pose.start - row.start > 0.5 ? fillet : 0;
      const right = row.end - pose.end > 0.5 ? fillet : 0;
      add(pose.start - left - pad, pose.end + right + pad, ...span(inner, inner + outward * (fillet + pad)));
      const wide = Math.min(row.start, pose.start - pad);
      const far = Math.max(row.end, pose.end + pad);
      const rowInner = row.side === "top" || row.side === "left" ? row.edge : row.edge - row.thickness;
      if (wide < row.start - 0.5 || far > row.end + 0.5) add(wide, far, rowInner, rowInner + row.thickness);
    }
    this.report(this.session, rects.slice(0, 8));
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
    if (this.lastRowRadius !== radius) {
      this.parts.row.style.borderRadius = radius;
      this.lastRowRadius = radius;
    }
  }

  private placeRow(box: { x: number; y: number }) {
    const row = this.row;
    if (!row) return;
    const across = row.side === "top" || row.side === "bottom";
    const inner = row.side === "top" || row.side === "left" ? row.edge : row.edge - row.thickness;
    const [x, y, width, height] = across
      ? [row.start - box.x, inner - box.y, row.end - row.start, row.thickness]
      : [inner - box.x, row.start - box.y, row.thickness, row.end - row.start];
    const prev = this.lastRow;
    const style = this.parts.row.style;
    if (prev.x !== x) {
      style.left = `${x}px`;
      prev.x = x;
    }
    if (prev.y !== y) {
      style.top = `${y}px`;
      prev.y = y;
    }
    if (prev.width !== width) {
      style.width = `${width}px`;
      prev.width = width;
    }
    if (prev.height !== height) {
      style.height = `${height}px`;
      prev.height = height;
    }
  }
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
  private paintGradient() {
    const { width, height } = this.box;
    const prev = this.lastGradient;
    if (prev.width === width && prev.height === height && prev.angle === this.angle) return;
    prev.width = width;
    prev.height = height;
    prev.angle = this.angle;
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
