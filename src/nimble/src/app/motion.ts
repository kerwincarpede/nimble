import { useLayoutEffect, useRef, type RefObject } from "react";

const EASE = "cubic-bezier(.3,.7,.1,1)";

export function reducedMotion(): boolean {
  return typeof window.matchMedia === "function" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

interface Place {
  left: number;
  top: number;
}

function placeIn(root: Place, element: Element): Place {
  const { left, top } = element.getBoundingClientRect();
  return { left: left - root.left, top: top - root.top };
}

export function useFlip(container: RefObject<HTMLElement | null>, order: unknown, rows = ":scope > [data-k]") {
  const last = useRef(new Map<string, Place>());
  const running = useRef(new Map<string, Animation>());
  useLayoutEffect(() => {
    const root = container.current;
    if (!root) return;
    const origin = root.getBoundingClientRect();
    const elements = [...root.querySelectorAll<HTMLElement>(rows)].map((element) => ({ element, key: element.dataset.k ?? "", seen: placeIn(origin, element) }));
    for (const animation of running.current.values()) animation.cancel();
    running.current.clear();
    const moved = elements.map((row) => ({ ...row, settled: placeIn(origin, row.element) }));
    if (!reducedMotion() && typeof Element.prototype.animate === "function") {
      for (const { element, key, seen, settled } of moved) {
        const before = last.current.get(key);
        if (!before) continue;
        const dx = before.left - settled.left + (seen.left - settled.left);
        const dy = before.top - settled.top + (seen.top - settled.top);
        if (Math.abs(dx) > 0.5 || Math.abs(dy) > 0.5) {
          const animation = element.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: "none" }], { duration: 240, easing: EASE });
          if (animation) running.current.set(key, animation);
        }
      }
    }
    last.current = new Map(moved.map(({ key, settled }) => [key, settled]));
  }, [container, order, rows]);
}
