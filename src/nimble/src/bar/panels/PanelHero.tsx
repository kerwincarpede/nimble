import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { ReadingRing } from "../glyphs/ReadingRing";
import { themeOf } from "../themes/themes";

export function PanelHero({ percent, icon, children }: { percent: number | null; icon: ReactNode; children: ReactNode }) {
  const root = useRef<HTMLDivElement>(null);
  const [ringed, setRinged] = useState(false);
  useLayoutEffect(() => {
    setRinged(themeOf(root.current?.closest<HTMLElement>("[data-skin]")?.dataset.skin)?.bar.heroRing === true);
  }, []);
  return (
    <div ref={root} className="bar-hero">
      {ringed && <ReadingRing percent={percent} className="bar-hero-ring">{icon}</ReadingRing>}
      {children}
    </div>
  );
}
