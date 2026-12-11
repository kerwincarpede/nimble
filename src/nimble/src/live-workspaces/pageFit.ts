import { useLayoutEffect, useState, type RefObject } from "react";

export const PAGE_STEPS = [1240, 1160, 1020, 900, 800, 560];

export function pageFit(width: number): string {
  return PAGE_STEPS.filter((step) => width <= step).join(" ");
}

export function usePageFit(page: RefObject<HTMLElement | null>, ready: boolean): string {
  const [fit, setFit] = useState("");
  useLayoutEffect(() => {
    const element = page.current;
    if (!ready || !element || typeof ResizeObserver === "undefined") return;
    const measure = () => { if (element.clientWidth) setFit(pageFit(element.clientWidth)); };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [page, ready]);
  return fit;
}
