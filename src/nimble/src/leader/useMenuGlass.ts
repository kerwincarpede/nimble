import { useEffect, type RefObject } from "react";
import { animating, barGlassUpdate, measureGlassTargets, sameGlassRects, type GlassRect } from "../bar/glass";

const SURFACES = [
  ".ov:not(.sk-orchid) .ov-panel:not(.waiting)",
  ".sk-orchid .ov-panel:not(.waiting) > :is(.ov-message, .ov-path)",
  ".sk-orchid .ov-panel:not(.waiting, .long) .ov-column",
  ".sk-orchid .long:not(.waiting) > .ov-wells i",
  ".ov-prompt",
  ".ov-feedback:not(:empty)",
].join(", ");

/** Keeps macOS's native glass behind the menu's surfaces alone, so the rest of its window stays clear. */
export function useMenuGlass(root: RefObject<HTMLElement | null>, seeThrough: boolean) {
  useEffect(() => {
    const element = root.current;
    if (!element || !seeThrough) return;
    let last: GlassRect[] = [];
    let frame = 0;
    const tick = () => {
      const panel = element.querySelector(".ov-panel");
      const fade = panel ? Number.parseFloat(getComputedStyle(panel).opacity) : 1;
      const rects = measureGlassTargets(element.querySelectorAll<HTMLElement>(SURFACES)).map((rect) => ({ ...rect, alpha: Math.min(rect.alpha, fade) }));
      if (!sameGlassRects(last, rects)) {
        last = rects;
        void barGlassUpdate(rects).catch(() => {});
      }
      frame = animating(element) ? requestAnimationFrame(tick) : 0;
    };
    const schedule = () => { if (!frame) frame = requestAnimationFrame(tick); };
    const changes = new MutationObserver(schedule);
    changes.observe(element, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ["class", "style", "data-leaving"] });
    window.addEventListener("resize", schedule);
    schedule();
    return () => {
      if (frame) cancelAnimationFrame(frame);
      changes.disconnect();
      window.removeEventListener("resize", schedule);
      if (last.length) void barGlassUpdate([]).catch(() => {});
    };
  }, [root, seeThrough]);
}
