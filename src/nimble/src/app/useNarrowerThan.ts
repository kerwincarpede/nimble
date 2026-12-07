import { useEffect, useState } from "react";

export function useNarrowerThan(limit: number): boolean {
  const [narrow, setNarrow] = useState(() => window.innerWidth < limit);
  useEffect(() => {
    const resize = () => setNarrow(window.innerWidth < limit);
    window.addEventListener("resize", resize);
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(([entry]) => setNarrow(entry.contentRect.width < limit));
    observer?.observe(document.documentElement);
    return () => {
      window.removeEventListener("resize", resize);
      observer?.disconnect();
    };
  }, [limit]);
  return narrow;
}
