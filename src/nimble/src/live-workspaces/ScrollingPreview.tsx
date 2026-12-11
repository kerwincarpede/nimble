import { useRef, useState, type CSSProperties } from "react";
import { Segmented } from "../app/controls";
import { displaySize, freeArea } from "./map/layout";
import type { Displays } from "./presentation";
import { stripWindows, WINDOWS_IN_MAIN, type Scrolling, type StripWindow } from "./scrolling";
import type { Easing, Gaps } from "./tiling";
import "./map/map.css";

const SAMPLES = ["Editor", "Browser", "Terminal", "Mail", "Notes", "Chat", "Calendar", "Music", "Photos"];
const STOPS = 5;

type Scene = "alone" | "beside" | "one";

const percent = (part: number, whole: number) => `${part * 100 / whole}%`;

export default function ScrollingPreview({ display, gaps, scrolling, animates, easing }: {
  display: Displays[number];
  gaps: Gaps;
  scrolling: Scrolling;
  animates: boolean;
  easing: Easing;
}) {
  const [scene, setScene] = useState<Scene>("alone");
  const [stop, setStop] = useState(1);
  const previous = useRef<HTMLButtonElement>(null);
  const next = useRef<HTMLButtonElement>(null);
  const size = displaySize(display);
  const area = freeArea(display, false);
  const portrait = size.height > size.width;
  const one = scene === "one";
  const centre = one ? 0 : stop;
  const wraps = scrolling.ends === "wrap";
  const each = WINDOWS_IN_MAIN[scrolling.zones];
  const windows = stripWindows({ area, gaps, scrolling, windows: one ? 1 : STOPS * each, centre, after: scene === "beside" });
  const sample = (window: number) => SAMPLES[window % SAMPLES.length];
  const centred = windows.filter(({ distance }) => distance === 0).map(({ window }) => sample(window));
  const step = (by: 1 | -1) => {
    const to = wraps ? (stop + by + STOPS) % STOPS : stop + by;
    setStop(to);
    if (!wraps && (to === 0 || to === STOPS - 1)) (to === 0 ? next : previous).current?.focus();
  };
  const style = ({ x, y, width, height, distance, hidden }: StripWindow): CSSProperties => ({
    left: percent(x, area.width), top: percent(y, area.height), width: percent(width, area.width), height: percent(height, area.height),
    zIndex: STOPS - Math.abs(distance), opacity: hidden ? 0 : 1,
  });
  return (
    <div className="wp-look-preview">
      <div className={`sc-desk${portrait ? " portrait" : ""}`} role="img" aria-label={`Scrolling on ${display.name}`}
        style={{ "--sc-ms": `${animates ? scrolling.duration : 0}ms`, "--sc-ease": easing } as CSSProperties}>
        <div className="dd sc-display" style={{ aspectRatio: `${size.width} / ${size.height}` }}>
          <span className="dd-bezel" />
          <div className="dd-screen">
            {area.y > 0 && <div className="dd-bar" style={{ height: percent(area.y, size.height) }} />}
            <div className="dd-area" style={{
              left: percent(area.x, size.width), top: percent(area.y, size.height), width: percent(area.width, size.width), height: percent(area.height, size.height),
            }}>
              {windows.map((window) => (
                <span key={window.window} className={`dd-win${window.distance === 0 && window.window === centre * each ? " focus" : ""}`} style={style(window)}>
                  <span className="dd-app">{sample(window.window)}</span><i />
                </span>
              ))}
            </div>
          </div>
        </div>
        {scene === "beside" && <span className="sc-next">Another display</span>}
      </div>
      <span className="ws-hidden" role="status">{centred.join(", ")} in the centre</span>
      <div className="wp-look-preview-tools">
        <Segmented<Scene> label="Preview with" size="sm" value={scene} onChange={setScene} options={[
          { value: "alone", label: "One display" },
          { value: "beside", label: portrait ? "Another below" : "Another on the right" },
          { value: "one", label: "Only one window" },
        ]} />
        <span className="sc-step">
          <button ref={previous} type="button" className="btn sm" disabled={one || (!wraps && stop === 0)} onClick={() => step(-1)}>Previous</button>
          <button ref={next} type="button" className="btn sm" disabled={one || (!wraps && stop === STOPS - 1)} onClick={() => step(1)}>Next window</button>
        </span>
      </div>
    </div>
  );
}
