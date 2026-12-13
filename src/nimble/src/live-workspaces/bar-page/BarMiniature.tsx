import { memo, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import type { BarPreview } from "../../bar/api";
import { BarFace } from "../../bar/BarFace";
import { SampleReadings } from "../../bar/SampleReadings";
import { sampleBarState } from "../../bar/sampleState";
import "../../bar/bar.css";
import { edgeOf, fitCanvas, placeIn, TILE_ASPECT } from "./miniature";
import "./bar-page.css";

const BarWindowPicture = memo(function BarWindowPicture({ bar }: { bar: BarPreview }) {
  const [x, y, width, height] = bar.frame;
  const style = { left: `${x}px`, top: `${y}px`, width: `${width}px`, height: `${height}px`, "--mini-window-width": `${width}px` } as CSSProperties;
  return (
    <div className="bar-mini-window" style={style}>
      <BarFace state={sampleBarState(bar.display)} />
    </div>
  );
});

export function BarMiniature({ size, bars, crop = false }: {
  /** The display's width and height in points. */
  size: [number, number];
  /** The bar windows to draw: a display's `bars`, or one preset's `previews`. */
  bars: BarPreview[];
  /** Fills a 16:10 tile, keeping the bar's edge in view, and draws a wide display on a 2560 by 1600 point canvas. */
  crop?: boolean;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [measured, setMeasured] = useState({ width: 0, height: 0 });
  useLayoutEffect(() => {
    const element = box.current;
    if (!element) return;
    const measure = () => setMeasured((current) => current.width === element.clientWidth && current.height === element.clientHeight
      ? current : { width: element.clientWidth, height: element.clientHeight });
    measure();
    if (typeof ResizeObserver !== "function") return;
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  const canvas = useMemo(() => crop ? fitCanvas(size, bars) : { size, bars }, [crop, size, bars]);
  const [width, height] = canvas.size;
  const notch = bars.find(({ display }) => display.notchHeight > 0 && display.notchWidth > 0)?.display;
  const edge = crop && bars.length ? edgeOf(bars[0].display) : null;
  const { scale, x, y } = placeIn(measured, canvas.size, edge);
  const screen = {
    width: `${width}px`,
    height: `${height}px`,
    transform: `translate(${x}px, ${y}px) scale(${scale})`,
  } as CSSProperties;
  return (
    <div ref={box} className="bar-mini" aria-hidden="true" inert data-edge={edge ?? undefined}
      style={{ aspectRatio: crop ? `${TILE_ASPECT[0]} / ${TILE_ASPECT[1]}` : `${width} / ${height}` }}>
      <div className="bar-mini-screen" style={screen}>
        {notch && <span className="bar-mini-notch" style={{
          width: `${notch.notchWidth}px`, height: `${notch.notchHeight}px`, left: `${(width - notch.notchWidth) / 2 + notch.notchOffset}px`,
        }} />}
        <SampleReadings>
          {canvas.bars.map((bar, index) => <BarWindowPicture key={`${index}:${bar.display.layout}`} bar={bar} />)}
        </SampleReadings>
      </div>
    </div>
  );
}
