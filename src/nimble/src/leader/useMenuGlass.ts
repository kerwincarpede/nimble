import { useEffect, type RefObject } from "react";
import { animating, barGlassUpdate, measureGlassTargets, sameGlassRects, type GlassRect } from "../bar/glass";

const GLASS_GONE = 0.4;
const NOTES = [".ov-prompt", ".ov-feedback:not(:empty)"];
const PANEL = [".ov-panel:not(.waiting)", ...NOTES].join(", ");
/** Orchid's menu is islands with clear gaps between them. */
const ISLANDS = [
  ".ov-panel:not(.waiting) > :is(.ov-message, .ov-path)",
  ".ov-panel:not(.waiting, .long) .ov-column",
  ".long:not(.waiting) > .ov-wells i",
  ".ov-snippets > :is(.ov-seek, .ov-body, .ov-foot)",
  ...NOTES,
].join(", ");

/** Keeps macOS's native glass behind the menu's surfaces alone, so the rest of its window stays clear. */
export function useMenuGlass(root: RefObject<HTMLElement | null>, glass: boolean) {
  useEffect(() => {
    const element = root.current;
    if (!element || !glass) return;
    let last: GlassRect[] = [];
    let frame = 0;
    const tick = () => {
      const panel = element.querySelector(".ov-panel");
      const fade = panel ? Number.parseFloat(getComputedStyle(panel).opacity) : 1;
      const rects = measureGlassTargets(element.querySelectorAll<HTMLElement>(element.matches(".sk-orchid") ? ISLANDS : PANEL)).map((rect) => ({ ...rect, alpha: Math.min(rect.alpha, fade) }))
        .filter(({ alpha }) => alpha >= GLASS_GONE);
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
    tick();
    return () => {
      if (frame) cancelAnimationFrame(frame);
      changes.disconnect();
      window.removeEventListener("resize", schedule);
      if (last.length) void barGlassUpdate([]).catch(() => {});
    };
  }, [root, glass]);
}
