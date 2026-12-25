import { memo, useCallback, useLayoutEffect, useMemo, useRef, type CSSProperties } from "react";
import { useHost } from "../../app/platform";
import type { BarDisplay } from "../../bar/api";
import { BarFace } from "../../bar/BarFace";
import { growsIsland } from "../../bar/island";
import { SampleReadings } from "../../bar/SampleReadings";
import { sampleBarState } from "../../bar/sampleState";

const DRAWINGS_KEPT = 64;
const drawings = new Map<string, Element>();

function keepDrawing(key: string, drawing: Element) {
  drawings.set(key, drawing);
  if (drawings.size > DRAWINGS_KEPT) drawings.delete(drawings.keys().next().value!);
}

const staysAsDrawn = (display: BarDisplay) => Boolean(display.shape) && !growsIsland(display);

const SampleFace = memo(function SampleFace({ picture, keep }: { picture: string; keep: (drawn: Element) => void }) {
  const bar = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const drawn = bar.current;
    return () => { if (drawn) keep(drawn); };
  }, [keep]);
  return <SampleReadings><BarFace still barRef={bar} state={sampleBarState(JSON.parse(picture) as BarDisplay)} /></SampleReadings>;
});

export function StillBar({ display, className, style }: { display: BarDisplay; className: string; style: CSSProperties }) {
  const { platform } = useHost();
  const frame = useRef<HTMLDivElement>(null);
  const picture = useMemo(() => JSON.stringify(display), [display]);
  const key = staysAsDrawn(display) ? `${style.width} ${style.height} ${platform} ${picture}` : null;
  const drawing = useMemo(() => key === null ? undefined : drawings.get(key), [key]);
  const drawnAs = useRef(key);
  useLayoutEffect(() => { drawnAs.current = key; }, [key]);
  const keep = useCallback((drawn: Element) => {
    const drawnKey = drawnAs.current;
    if (drawnKey !== null && !drawings.has(drawnKey) && document.fonts?.status !== "loading") keepDrawing(drawnKey, drawn.cloneNode(true) as Element);
  }, []);
  useLayoutEffect(() => {
    if (!drawing || !frame.current) return;
    const shown = drawing.parentNode ? drawing.cloneNode(true) as Element : drawing;
    frame.current.append(shown);
    return () => shown.remove();
  }, [drawing]);
  return (
    <div ref={frame} className={className} style={style}>
      {!drawing && <SampleFace key={key === null ? null : picture} picture={picture} keep={keep} />}
    </div>
  );
}
