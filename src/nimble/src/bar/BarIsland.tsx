import { useLayoutEffect, useRef, type ReactNode } from "react";

export function BarIsland({ zone, children }: { zone: string; children: ReactNode }) {
  const root = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const island = root.current;
    if (!island) return;
    const mark = () => { island.toggleAttribute("data-empty", !island.querySelector(".bar-cap:not(:empty)")); };
    mark();
    const observer = new MutationObserver(mark);
    observer.observe(island, { childList: true, subtree: true });
    return () => observer.disconnect();
  }, []);
  return <div ref={root} className="bar-preset-island" data-zone={zone}>{children}</div>;
}
