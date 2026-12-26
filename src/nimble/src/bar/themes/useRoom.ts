import { useLayoutEffect, useRef, type RefObject } from "react";

const PARTS = ".bar-preset-surface, .bar-cap:not(.bar-preset-workspaces, .bar-error-cap)";

export function useRoom<Shown>(shown: Shown, fit: (bar: HTMLElement, shown: Shown) => void, clear: (bar: HTMLElement) => void, figures = ""): RefObject<HTMLSpanElement | null> {
  const mark = useRef<HTMLSpanElement>(null);
  const now = useRef(shown);
  const watch = useRef<() => void>(() => {});

  useLayoutEffect(() => {
    const bar = mark.current?.closest<HTMLElement>(".workspace-bar");
    if (!bar) return;
    let frame = 0;
    const later = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        fit(bar, now.current);
        watch.current();
      });
    };
    const watched = new WeakSet<Element>();
    const sizes = typeof ResizeObserver === "function" ? new ResizeObserver(later) : null;
    const arrivals = new MutationObserver(later);
    if (bar.matches(".bar-rail")) sizes?.observe(bar);
    watch.current = () => {
      for (const part of bar.querySelectorAll(`.bar-preset-zone, ${PARTS}${figures && `, ${figures}`}`)) {
        if (watched.has(part)) continue;
        watched.add(part);
        const zone = part.matches(".bar-preset-zone");
        if (!zone) sizes?.observe(part);
        if (zone || part.matches(".bar-cap")) arrivals.observe(part, { childList: true });
      }
    };
    document.fonts?.ready.then(later).catch(() => {});
    return () => {
      sizes?.disconnect();
      arrivals.disconnect();
      cancelAnimationFrame(frame);
      watch.current = () => {};
      clear(bar);
    };
  }, [fit, clear, figures]);

  useLayoutEffect(() => {
    const bar = mark.current?.closest<HTMLElement>(".workspace-bar");
    if (!bar) return;
    now.current = shown;
    fit(bar, shown);
    watch.current();
  });

  return mark;
}
