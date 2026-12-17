import { memo, useLayoutEffect, useMemo, useRef, type CSSProperties } from "react";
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

const SampleFace = memo(function SampleFace({ picture }: { picture: string }) {
  return <SampleReadings><BarFace still state={sampleBarState(JSON.parse(picture) as BarDisplay)} /></SampleReadings>;
});

export function StillBar({ display, className, style }: { display: BarDisplay; className: string; style: CSSProperties }) {
  const { platform } = useHost();
  const frame = useRef<HTMLDivElement>(null);
  const picture = useMemo(() => JSON.stringify(display), [display]);
  const key = staysAsDrawn(display) ? `${platform} ${picture}` : null;
  const drawing = useMemo(() => key === null ? undefined : drawings.get(key), [key]);
  useLayoutEffect(() => {
    if (key === null || !frame.current) return;
    if (!drawing) {
      const drawn = frame.current.firstElementChild;
      return () => { if (drawn && !drawings.has(key)) keepDrawing(key, drawn.cloneNode(true) as Element); };
    }
    const shown = drawing.parentNode ? drawing.cloneNode(true) as Element : drawing;
    frame.current.append(shown);
    return () => shown.remove();
  }, [key, drawing]);
  return (
    <div ref={frame} className={className} style={style}>
      {!drawing && <SampleFace key={key} picture={picture} />}
    </div>
  );
}
