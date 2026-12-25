import { invoke } from "@tauri-apps/api/core";
import { useEffect, type RefObject } from "react";
import { LEAVING, MOTION_EVENT } from "./barMotion";
import { themeOf } from "./themes/themes";

export interface GlassRect {
  x: number;
  y: number;
  width: number;
  height: number;
  radius: number;
  topRadius: number;
  alpha: number;
}

function onlyLeaving(record: MutationRecord): boolean {
  const changed = [...record.addedNodes, ...record.removedNodes];
  return changed.length > 0 && changed.every((node) => node instanceof Element && node.classList.contains(LEAVING));
}

export function barGlassUpdate(rects: GlassRect[]): Promise<void> {
  return invoke("bar_glass_update", { rects });
}

const CAPSULE_EARS = '.bar-preset[data-skin="capsule"][data-notch] > .bar-preset-surface > .bar-preset-zone';

/**
 * Native glass goes behind Nimble's capsules, panels, and a preset's surface
 * or islands; a preset's capsules sit flat on its surface. A theme made of
 * capsules has no surface: they have separate panes and the Workspaces tab uses
 * CSS alone so its square and rounded corners can share an edge. Halo's
 * island takes glass except where it is the black camera housing, and Tide's
 * card is two cards beside one. Beside a camera Dynamic Capsule's surface is
 * clear and wider than its two ears, so the ears take one pane between them.
 * Halo's, Orchid's and Tide's panels take none.
 */
export function glassSelector(theme: string, sleeve: string, skin?: string): string {
  const surface = themeOf(skin)?.bar.body === "capsules" ? [".bar-preset-zone > .bar-cap:not(.bar-preset-workspaces)"]
    : skin === "halo" ? [".bar-preset:not([data-notch]) > .bar-preset-surface"]
    : skin === "tide" ? [".bar-preset:not([data-notch]) > .bar-preset-surface", ".bar-preset[data-notch] .bar-preset-surface > .bar-preset-zone"]
    : skin === "capsule" ? [".bar-preset:not([data-notch]) > .bar-preset-surface", CAPSULE_EARS, ".bar-preset-island"]
    : [".bar-preset-surface", ".bar-preset-island"];
  // Halo's panels are near-opaque on their own: native glass behind one that
  // fades out would linger as a pane after its contents have gone.
  const panels = skin === "halo" || skin === "orchid" || skin === "tide" ? [] : [".bar-panel"];
  const parts = theme === "glass" ? [".bar-cap:not(.bar-preset .bar-cap)", ...panels, ...surface] : [];
  if (sleeve === "glass") parts.push(".bar-capsules .bar-centre");
  if (sleeve === "split") parts.push(".bar-capsules .bar-centre.bar-split .bar-workspace-row");
  return parts.join(", ") || ":not(*)";
}

const px = (value: string) => Number.parseFloat(value) || 0;

export function clipInsets(clipPath: string, width: number, height: number): [number, number, number, number] {
  const match = /^inset\(([^)]*)\)$/.exec(clipPath.trim());
  if (!match) return [0, 0, 0, 0];
  const values = match[1].split(/\s+round\s+/)[0].trim().split(/\s+/).filter(Boolean);
  if (values.length === 0) return [0, 0, 0, 0];
  const [top, right = top, bottom = top, left = right] = values;
  const length = (value: string, of: number) => Math.max(0, value.endsWith("%") ? (Number.parseFloat(value) || 0) * of / 100 : px(value));
  return [length(top, height), length(right, width), length(bottom, height), length(left, width)];
}

function measureGlassElement(element: HTMLElement): GlassRect | null {
  const box = element.getBoundingClientRect();
  const style = getComputedStyle(element);
  const clipPath = style.clipPath;
  let x = Math.round(box.left);
  let y = Math.round(box.top);
  let width = Math.round(box.width);
  let height = Math.round(box.height);
  if (clipPath && clipPath !== "none") {
    const offsetWidth = element.offsetWidth;
    const offsetHeight = element.offsetHeight;
    const scaleX = offsetWidth > 0 ? box.width / offsetWidth : 1;
    const scaleY = offsetHeight > 0 ? box.height / offsetHeight : 1;
    const [top, right, bottom, left] = clipInsets(clipPath, offsetWidth, offsetHeight);
    x = Math.round(box.left + left * scaleX);
    y = Math.round(box.top + top * scaleY);
    width = Math.round(box.width - (left + right) * scaleX);
    height = Math.round(box.height - (top + bottom) * scaleY);
  }
  if (width < 1 || height < 1) return null;
  const opacity = Number.parseFloat(style.opacity);
  return {
    x,
    y,
    width,
    height,
    radius: Math.max(px(style.borderBottomLeftRadius), px(style.borderBottomRightRadius)),
    topRadius: px(style.borderTopLeftRadius),
    alpha: Number.isFinite(opacity) ? Math.round(Math.min(1, Math.max(0, opacity)) * 100) / 100 : 1,
  };
}

function withinSurface(ears: GlassRect, surface: GlassRect | null): GlassRect | null {
  if (!surface) return null;
  const left = Math.max(ears.x, surface.x);
  const right = Math.min(ears.x + ears.width, surface.x + surface.width);
  return right - left < 1 ? null : { ...ears, x: left, width: right - left, alpha: Math.min(ears.alpha, surface.alpha) };
}

function measureEars(ears: HTMLElement[]): GlassRect | null {
  const rects = ears.map(measureGlassElement).filter((rect) => rect !== null);
  if (!rects.length) return null;
  const left = Math.min(...rects.map((rect) => rect.x));
  const right = Math.max(...rects.map((rect) => rect.x + rect.width));
  const joined = { ...rects[0], x: left, width: right - left, radius: Math.max(...rects.map((rect) => rect.radius)) };
  return withinSurface(joined, ears[0].parentElement && measureGlassElement(ears[0].parentElement));
}

export function measureGlassTargets(targets: Iterable<HTMLElement>): GlassRect[] {
  const shown = [...targets].filter((element) => element.isConnected);
  const ears = shown.filter((element) => element.matches(CAPSULE_EARS));
  return shown.flatMap((element) => {
    if (ears.includes(element) && element !== ears[0]) return [];
    return (ears.includes(element) ? measureEars(ears) : measureGlassElement(element)) ?? [];
  });
}

export function glassRects(root: HTMLElement, theme: string, sleeve: string, skin?: string): GlassRect[] {
  return measureGlassTargets(root.querySelectorAll<HTMLElement>(glassSelector(theme, sleeve, skin)));
}

export function sameGlassRects(a: GlassRect[], b: GlassRect[]): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i += 1) {
    const left = a[i];
    const right = b[i];
    if (
      left.x !== right.x
      || left.y !== right.y
      || left.width !== right.width
      || left.height !== right.height
      || left.radius !== right.radius
      || left.topRadius !== right.topRadius
      || left.alpha !== right.alpha
    ) {
      return false;
    }
  }
  return true;
}

function affectsGlassTarget(target: EventTarget | null | undefined, selector: string): boolean {
  if (!(target instanceof Element)) return true;
  return target.matches(selector) || target.querySelector(selector) !== null;
}

export function animating(root: HTMLElement, selector?: string): boolean {
  return typeof root.getAnimations === "function"
    && root.getAnimations({ subtree: true }).some((animation) => {
      if (!animation.pending && animation.playState !== "running") return false;
      if (animation.effect?.getComputedTiming().iterations === Infinity) return false;
      if (!selector) return true;
      const target = (animation.effect as KeyframeEffect | null | undefined)?.target;
      return affectsGlassTarget(target, selector);
    });
}

export function useGlass(root: RefObject<HTMLElement | null>, theme: string, sleeve: string, layoutKey: unknown, skin?: string, enabled = true) {
  useEffect(() => {
    const element = root.current;
    if (!enabled || !element) return;
    if (theme !== "glass" && sleeve === "black") return;
    const selector = glassSelector(theme, sleeve, skin);
    let last: GlassRect[] = [];
    let frame = 0;
    let targets: HTMLElement[] = [];
    let targetsDirty = true;
    const resize = typeof ResizeObserver === "function" ? new ResizeObserver(() => schedule()) : null;
    const sized = new Set<Element>();
    const syncTargets = () => {
      if (!targetsDirty) return;
      targetsDirty = false;
      targets = Array.from(element.querySelectorAll<HTMLElement>(selector));
      if (!resize) return;
      for (const target of targets) {
        if (!sized.has(target)) {
          sized.add(target);
          resize.observe(target);
        }
      }
      for (const target of sized) {
        if (!target.isConnected) {
          sized.delete(target);
          resize.unobserve(target);
        }
      }
    };
    const tick = () => {
      frame = 0;
      syncTargets();
      const rects = measureGlassTargets(targets);
      if (!sameGlassRects(last, rects)) {
        last = rects;
        void barGlassUpdate(rects).catch(() => {});
      }
      if (animating(element, selector)) frame = requestAnimationFrame(tick);
    };
    const schedule = () => { if (!frame) frame = requestAnimationFrame(tick); };
    const moves = (records: MutationRecord[]) => {
      let relevant = false;
      for (const record of records) {
        const quiet = (record.target instanceof Element ? record.target : record.target.parentElement)?.closest(`.bar-system-value, .halo-shape, .halo-reach, .${LEAVING}`);
        if (quiet || onlyLeaving(record)) continue;
        relevant = true;
        if (record.type === "childList" || record.attributeName === "class") {
          targetsDirty = true;
        }
      }
      if (relevant) schedule();
    };
    const onAnimation = (event: Event) => {
      if (affectsGlassTarget(event.target, selector)) schedule();
    };
    const mutation = typeof MutationObserver === "function" ? new MutationObserver(moves) : null;
    mutation?.observe(element, { subtree: true, childList: true, attributes: true, attributeFilter: ["class", "style"] });
    element.addEventListener("animationstart", onAnimation);
    element.addEventListener("transitionrun", onAnimation);
    element.addEventListener(MOTION_EVENT, schedule);
    window.addEventListener("resize", schedule);
    schedule();
    return () => {
      if (frame) cancelAnimationFrame(frame);
      mutation?.disconnect();
      resize?.disconnect();
      element.removeEventListener("animationstart", onAnimation);
      element.removeEventListener("transitionrun", onAnimation);
      element.removeEventListener(MOTION_EVENT, schedule);
      window.removeEventListener("resize", schedule);
      if (last.length > 0) void barGlassUpdate([]).catch(() => {});
    };
  }, [root, theme, sleeve, layoutKey, skin, enabled]);
}
