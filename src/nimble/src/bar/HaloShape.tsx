import { memo, useId, useLayoutEffect, useRef } from "react";
import { Island } from "./island";

/**
 * Halo's island drawn as one outline behind its row: the fill, the rim, the
 * shadow and the camera housing's shoulders. When details open, the same
 * outline grows to hold them. `layout` changes when the row moves to another
 * edge or round the camera, so the island measures it again.
 */
export const HaloShape = memo(function HaloShape({ open, layout }: { open: boolean; layout: string }) {
  const shape = useRef<HTMLDivElement>(null);
  const fill = useRef<HTMLDivElement>(null);
  const rim = useRef<SVGPathElement>(null);
  const gradient = useRef<SVGLinearGradientElement>(null);
  const row = useRef<HTMLElement>(null);
  const body = useRef<HTMLElement>(null);
  const reach = useRef<HTMLDivElement>(null);
  const island = useRef<Island | null>(null);
  const id = `halo-rim-${useId().replace(/[^\w-]/g, "")}`;

  useLayoutEffect(() => {
    const bar = shape.current?.closest<HTMLElement>(".workspace-bar");
    if (!bar || !shape.current || !fill.current || !rim.current || !gradient.current || !row.current || !body.current || !reach.current) return;
    const drawn = new Island(bar, {
      shape: shape.current, fill: fill.current, rim: rim.current, gradient: gradient.current,
      row: row.current, body: body.current, reach: reach.current,
    });
    island.current = drawn;
    const refresh = () => drawn.refresh();
    const surface = bar.querySelector(":scope > .bar-preset-surface");
    const observer = typeof ResizeObserver === "function" ? new ResizeObserver(refresh) : null;
    if (surface) observer?.observe(surface);
    window.addEventListener("resize", refresh);
    return () => {
      observer?.disconnect();
      window.removeEventListener("resize", refresh);
      drawn.detach();
      island.current = null;
    };
  }, []);

  useLayoutEffect(() => {
    island.current?.refresh();
  }, [layout]);

  useLayoutEffect(() => {
    if (!open) island.current?.release();
  }, [open]);

  return (
    <>
      <div ref={reach} className="halo-reach" aria-hidden="true" hidden />
      <div ref={shape} className="halo-shape" aria-hidden="true">
        <i ref={row} className="halo-shade" />
        <i ref={body} className="halo-shade" hidden />
        <div ref={fill} className="halo-fill"><i className="halo-solid" /></div>
        <svg className="halo-rim" width="100%" height="100%">
          <defs>
            <linearGradient ref={gradient} id={id} gradientUnits="userSpaceOnUse">
              <stop offset="0" className="halo-rim-start" />
              <stop offset=".4" className="halo-rim-fade-start" />
              <stop offset=".6" className="halo-rim-fade-end" />
              <stop offset="1" className="halo-rim-end" />
            </linearGradient>
          </defs>
          <path ref={rim} stroke={`url(#${id})`} />
        </svg>
      </div>
    </>
  );
});
