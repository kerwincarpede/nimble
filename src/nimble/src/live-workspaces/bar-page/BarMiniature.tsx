import { memo, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import type { BarPreview } from "../../bar/api";
import { BarFace } from "../../bar/BarFace";
import { SampleReadings } from "../../bar/SampleReadings";
import { sampleBarState } from "../../bar/sampleState";
import "../../bar/bar.css";
import { BAND_CANVAS, BAND_VIEW, bandEdge, bandWindow, edgeOf, fitCanvas, placeBand, placeIn, TILE_ASPECT } from "./miniature";
import "./bar-page.css";

const ORIGINS = { top: "50% 0", bottom: "50% 100%", left: "0 50%", right: "100% 50%" } as const;

const BarWindowPicture = memo(function BarWindowPicture({ bar, magnify, compact }: { bar: BarPreview; magnify: number; compact: boolean }) {
  const [x, y, frameWidth, frameHeight] = bar.frame;
  const edge = edgeOf(bar.display);
  const across = edge === "top" || edge === "bottom";
  const width = across ? frameWidth / magnify : frameWidth;
  const height = across ? frameHeight : frameHeight / magnify;
  const style = {
    left: `${x + (frameWidth - width) / 2}px`, top: `${y + (frameHeight - height) / 2}px`, width: `${width}px`, height: `${height}px`,
    "--mini-window-width": `${width}px`,
    ...(magnify !== 1 && { transform: `scale(${magnify})`, transformOrigin: ORIGINS[edge] }),
  } as CSSProperties;
  return (
    <div className="bar-mini-window" style={style}>
      <BarFace state={sampleBarState(compact || (across && magnify > 1) ? { ...bar.display, narrow: true } : bar.display)} />
    </div>
  );
});

export function BarMiniature({ size, bars, crop = false, band = false, wallpaper = true, magnify = 1 }: {
  /** The display's width and height in points. */
  size: [number, number];
  /** The bar windows to draw: a display's `bars`, or one preset's `previews`. */
  bars: BarPreview[];
  /** Fills a 16:10 tile, keeping the bar's edge in view, and draws the display on a 720 by 450 point canvas so the bar reads at tile size. */
  crop?: boolean;
  band?: boolean;
  /** Draws the sample wallpaper behind the bars; without it the miniature fills its parent, as on the display map. */
  wallpaper?: boolean;
  /** Draws each bar this many times thicker from its own edge, keeping its length, so a small map still shows it. */
  magnify?: number;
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
  const canvas = useMemo(() => band ? fitCanvas(size, bars, BAND_CANVAS) : crop ? fitCanvas(size, bars) : { size, bars }, [band, crop, size, bars]);
  const [width, height] = canvas.size;
  const notch = bars.find(({ display }) => display.notchHeight > 0 && display.notchWidth > 0)?.display;
  const edge = crop && bars.length ? edgeOf(bars[0].display) : null;
  const { scale, x, y } = band ? placeBand(measured, canvas.size, bandEdge(bars)) : placeIn(measured, canvas.size, edge);
  const app = band && bars.length ? bandWindow(canvas.size, canvas.bars) : null;
  const aspect = band ? `${BAND_VIEW[0]} / ${BAND_VIEW[1]}` : crop ? `${TILE_ASPECT[0]} / ${TILE_ASPECT[1]}` : `${width} / ${height}`;
  const screen = {
    width: `${width}px`,
    height: `${height}px`,
    transform: `translate(${x}px, ${y}px) scale(${scale})`,
  } as CSSProperties;
  return (
    <div ref={box} className={wallpaper ? "bar-mini" : "bar-mini bar-mini-bare"} aria-hidden="true" inert data-edge={edge ?? undefined}
      data-band={band ? bandEdge(bars) : undefined} style={wallpaper ? { aspectRatio: aspect } : undefined}>
      <div className="bar-mini-screen" style={screen}>
        {app && app.width > 0 && app.height > 0 && <span className="bar-mini-app" style={{
          left: `${app.x}px`, top: `${app.y}px`, width: `${app.width}px`, height: `${app.height}px`,
        }}><i /><i /><i /></span>}
        {notch && <span className="bar-mini-notch" style={{
          width: `${notch.notchWidth}px`, height: `${notch.notchHeight}px`, left: `${(width - notch.notchWidth) / 2 + notch.notchOffset}px`,
        }} />}
        <SampleReadings>
          {canvas.bars.map((bar, index) => <BarWindowPicture key={`${index}:${bar.display.layout}`} bar={bar} magnify={magnify} compact={crop || band} />)}
        </SampleReadings>
      </div>
    </div>
  );
}
