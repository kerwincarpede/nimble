import { useLayoutEffect, useMemo, useRef, useState } from "react";
import type { BarPreview } from "../../bar/api";
import { BarMiniature } from "../bar-page/BarMiniature";
import { edgeOf, fitCanvas } from "../bar-page/miniature";

const COMFORTABLE = 1400;
const SMALLEST = .32;
const THINNEST = 28;
const LARGEST = .9;
const DOWN = { height: 240, scale: .4 };
const NARROW = 1300;

export default function BarStrip({ size, bars }: { size: [number, number]; bars: BarPreview[] }) {
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(900);
  useLayoutEffect(() => {
    const element = box.current;
    if (!element || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => { if (element.clientWidth) setWidth(element.clientWidth); });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  const edge = bars.length ? edgeOf(bars[0].display) : "top";
  const down = edge === "left" || edge === "right";
  const scale = Math.max(width / size[0], down ? DOWN.scale : Math.min(LARGEST, Math.max(SMALLEST, width / COMFORTABLE)));
  const height = down ? DOWN.height : Math.max(THINNEST, Math.round(64 * scale));
  const canvas = useMemo(() => {
    const limit: [number, number] = [width / scale, height / scale];
    const fitted = fitCanvas(size, bars, limit);
    return { size: fitted.size, bars: fitted.size[0] < NARROW ? fitted.bars.map((bar) => ({ ...bar, display: { ...bar.display, narrow: true } })) : fitted.bars };
  }, [size, bars, width, height, scale]);
  return (
    <div ref={box} className="tp-strip" style={{ height }}>
      {bars.length > 0 && <BarMiniature size={canvas.size} bars={canvas.bars} />}
    </div>
  );
}
