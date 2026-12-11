import { useEffect, useId, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { Segmented, Switch } from "../app/controls";
import Dialog from "../app/Dialog";
import { rangeFill } from "../focus/highlight";
import type { Displays } from "./presentation";
import { MOST_SHOWN, saveScrolling, scrollingSettings, type PeekSide, type ScrollingSettings, type SharedEdge, type SideAmounts, type SingleWindow, type StripEnds } from "./scrolling";
import ScrollingPreview from "./ScrollingPreview";
import { MAIN_AREAS, peekText, sidePlacementText, SIDE_PLACEMENTS } from "./scrollingText";
import type { SetupProps } from "./SetupControls";
import type { Gaps, TilingSettings } from "./tiling";
import "../app/settings.css";
import "../bar/edit-look.css";
import "./scrolling.css";

const SAVE_DELAY = 120;
const FIX_FIRST = "Fix the configuration first.";

export interface OwnAmount {
  id: string;
  name: string;
  portrait: boolean;
  peek: SideAmounts;
}

function Row({ label, text, htmlFor, children }: { label: string; text?: string; htmlFor?: string; children: ReactNode }) {
  return (
    <div className="set-row">
      <div><b>{htmlFor ? <label htmlFor={htmlFor}>{label}</label> : label}</b>{text && <p>{text}</p>}</div>
      {children}
    </div>
  );
}

function AmountRow({ label, value, disabled, onChange }: { label: string; value: number; disabled: boolean; onChange: (value: number) => void }) {
  const id = useId();
  return (
    <Row label={label} htmlFor={id}>
      <div className="row-actions bar-preset-slider">
        <input id={id} type="range" min={0} max={MOST_SHOWN} step={1} value={value} disabled={disabled} aria-valuetext={`${value}%`}
          style={{ "--p": `${rangeFill(value, 0, MOST_SHOWN)}%` } as CSSProperties} onChange={(event) => onChange(Number(event.currentTarget.value))} />
        <output htmlFor={id}>{value}%</output>
      </div>
    </Row>
  );
}

export default function EditScrolling({ tiling, display, gaps, own, animated, disabled, save, onOpenDisplay, onClose }: {
  tiling: TilingSettings;
  display: Displays[number];
  gaps: Gaps;
  own: OwnAmount[];
  animated: boolean;
  disabled: boolean;
  save: SetupProps["save"];
  onOpenDisplay: (id: string) => void;
  onClose: () => void;
}) {
  const [draft, setDraft] = useState<Partial<ScrollingSettings>>({});
  const waiting = useRef<{ timer: number; change: Partial<ScrollingSettings> } | null>(null);
  const runs = useRef(0);
  const shown = saveScrolling(tiling, draft);
  const scrolling = scrollingSettings(shown);
  const separate = typeof shown.scrolling?.peek === "object";
  const portrait = display.workArea.height > display.workArea.width;
  const locked = disabled ? FIX_FIRST : undefined;

  const flush = () => {
    const last = waiting.current;
    if (!last) return;
    window.clearTimeout(last.timer);
    waiting.current = null;
    const run = ++runs.current;
    void save((current) => saveScrolling(current, last.change)).then(() => {
      if (run === runs.current && !waiting.current) setDraft({});
    });
  };
  const latestFlush = useRef(flush);
  useEffect(() => { latestFlush.current = flush; });
  useEffect(() => () => latestFlush.current(), []);

  const edit = (change: Partial<ScrollingSettings>) => {
    setDraft((current) => ({ ...current, ...change }));
    window.clearTimeout(waiting.current?.timer);
    waiting.current = { change: { ...waiting.current?.change, ...change }, timer: window.setTimeout(() => latestFlush.current(), SAVE_DELAY) };
  };
  const setSide = (side: PeekSide, value: number) => edit({ peek: { ...scrolling.peek, [side]: value } });
  const choices = <T extends string>(options: { value: T; label: string }[]) => options.map(({ value, label }) => ({ value, label, disabled: locked }));
  const next = portrait
    ? { label: "With a display below", narrow: "The window below shortens, so it stays on its own display.", tuck: "The window below tucks behind and shows its bottom edge.", other: "In landscape, this is the display on the right." }
    : { label: "With a display on the right", narrow: "The right window narrows, so it stays on its own display.", tuck: "The right window tucks behind and shows its right side.", other: "In portrait, this is the display below." };

  return (
    <Dialog title="Edit scrolling" eyebrow="Layout and spacing" className="wp-big wp-look-dialog sc-dialog" onClose={onClose}
      below={<ScrollingPreview display={display} gaps={gaps} scrolling={scrolling} animates={animated && scrolling.animate} easing={tiling.animation?.easing ?? "ease-out"} />}
      footer={<><span className="why">Changes show on every Workspace using Scrolling as you make them.</span><button type="button" className="btn ink" onClick={onClose}>Done</button></>}>
      <div className="wp-look-scroll sc-fields">
        <section className="wp-look-section" aria-labelledby="sc-sides-title">
          <h3 id="sc-sides-title">Side windows</h3>
          <div className="set-group">
            {separate ? <>
              <AmountRow label={portrait ? "Show above" : "Show on the left"} value={scrolling.peek.left} disabled={disabled} onChange={(value) => setSide("left", value)} />
              <AmountRow label={portrait ? "Show below" : "Show on the right"} value={scrolling.peek.right} disabled={disabled} onChange={(value) => setSide("right", value)} />
            </> : <AmountRow label="Show on each side" value={scrolling.peek.left} disabled={disabled} onChange={(peek) => edit({ peek })} />}
            <Row label="Same on both sides" text={separate && scrolling.peek.left !== scrolling.peek.right ? "The main window sits off centre." : undefined}>
              <Switch label="Same on both sides" checked={!separate} disabled={disabled} onChange={(same) => edit({ peek: same ? scrolling.peek.left : scrolling.peek })} />
            </Row>
            <Row label="How they sit" text={sidePlacementText(scrolling.sides, portrait)}>
              <Segmented label="How they sit" size="sm" value={scrolling.sides} options={choices(SIDE_PLACEMENTS)} onChange={(sides) => edit({ sides })} />
            </Row>
            {scrolling.sides !== "fit" && <Row label={next.label} text={`${next[scrolling.shared]} ${next.other}`}>
              <Segmented label={next.label} size="sm" value={scrolling.shared} onChange={(shared) => edit({ shared })}
                options={choices<SharedEdge>([{ value: "narrow", label: "Narrow it" }, { value: "tuck", label: "Tuck it behind" }])} />
            </Row>}
          </div>
          {own.length > 0 && <p className="ws-muted">{own.map(({ id, name, portrait: tall, peek }) => (
            <span key={id}><button type="button" className="ws-link" onClick={() => onOpenDisplay(id)}>{name}</button> shows {peekText(peek, tall)}. </span>
          ))}</p>}
        </section>
        <section className="wp-look-section" aria-labelledby="sc-main-title">
          <h3 id="sc-main-title">Main area</h3>
          <div className="set-group">
            <Row label="Zones" text="New windows fill free zones first.">
              <Segmented label="Zones in the main area" size="sm" value={scrolling.zones} options={choices(MAIN_AREAS)} onChange={(zones) => edit({ zones })} />
            </Row>
            <Row label="Only one window">
              <Segmented label="Only one window" size="sm" value={scrolling.single} onChange={(single) => edit({ single })}
                options={choices<SingleWindow>([{ value: "centre", label: "Keep centred" }, { value: "fill", label: "Fill the display" }])} />
            </Row>
            <Row label="First and last window">
              <Segmented label="First and last window" size="sm" value={scrolling.ends} onChange={(ends) => edit({ ends })}
                options={choices<StripEnds>([{ value: "space", label: "Leave space" }, { value: "wrap", label: "Wrap around" }])} />
            </Row>
          </div>
          <p className="ws-muted">{animated ? "Gaps and animation are" : "Gaps are"} on Layout and spacing.</p>
        </section>
      </div>
    </Dialog>
  );
}
