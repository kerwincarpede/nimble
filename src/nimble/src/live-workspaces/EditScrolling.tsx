import { useEffect, useId, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { Segmented, Switch } from "../app/controls";
import Dialog from "../app/Dialog";
import Dropdown from "../app/Dropdown";
import { rangeFill } from "../focus/highlight";
import type { Displays } from "./presentation";
import {
  MOST_SHOWN, ownPeekSetting, saveScrolling, scrollingFor, scrollingSettings, setOwnPeek,
  type Peek, type PeekSide, type ScrollingSettings, type SharedEdge, type SideAmounts, type SingleWindow, type StripEnds,
} from "./scrolling";
import ScrollingPreview from "./ScrollingPreview";
import { MAIN_AREAS, peekText, sidePlacementText, SIDE_PLACEMENTS } from "./scrollingText";
import { StillNote } from "./AnimationFields";
import { NumberField, type SetupProps } from "./SetupControls";
import { effectiveGaps, MAX_ANIMATION_MS, type DisplayInfo, type Easing, type TilingSettings } from "./tiling";
import "../app/settings.css";
import "../bar/edit-look.css";
import "./scrolling.css";

const SAVE_DELAY = 120;
const FIX_FIRST = "Fix the configuration first.";
const EVERY_DISPLAY = "";

interface Draft {
  shared: Partial<ScrollingSettings>;
  own: Record<string, Peek | null>;
}

const NO_CHANGE: Draft = { shared: {}, own: {} };

const merged = (first: Draft, then: Partial<Draft>): Draft =>
  ({ shared: { ...first.shared, ...then.shared }, own: { ...first.own, ...then.own } });

function applyDraft(tiling: TilingSettings, { shared, own }: Draft, known: DisplayInfo[]): TilingSettings {
  return Object.entries(own).reduce((settings, [id, peek]) => {
    const display = known.find((entry) => entry.id === id);
    return display ? setOwnPeek(settings, display, known, peek) : settings;
  }, Object.keys(shared).length ? saveScrolling(tiling, shared) : tiling);
}

const asPeek = ({ left, right }: SideAmounts): Peek => left === right ? left : { left, right };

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

export default function EditScrolling({ tiling, displays, known, own, animated, disabled, save, onOpenDisplay, onClose }: {
  tiling: TilingSettings;
  displays: Displays;
  known: DisplayInfo[];
  own: OwnAmount[];
  animated: boolean;
  disabled: boolean;
  save: SetupProps["save"];
  onOpenDisplay: (id: string) => void;
  onClose: () => void;
}) {
  const [draft, setDraft] = useState<Draft>(NO_CHANGE);
  const [target, setTarget] = useState(EVERY_DISPLAY);
  const waiting = useRef<{ timer: number; change: Draft } | null>(null);
  const runs = useRef(0);
  const shown = applyDraft(tiling, draft, known);
  const chosen = displays.find(({ id }) => id === target);
  const display = chosen ?? displays.find(({ primary }) => primary) ?? displays[0];
  const everywhere = scrollingSettings(shown);
  const scrolling = chosen ? scrollingFor(shown, chosen, known) : everywhere;
  const peekSetting = chosen ? ownPeekSetting(shown, chosen, known) : shown.scrolling?.peek;
  const amounts = !chosen || peekSetting !== undefined;
  const separate = typeof peekSetting === "object";
  const portrait = display.workArea.height > display.workArea.width;
  const locked = disabled ? FIX_FIRST : undefined;

  const flush = () => {
    const last = waiting.current;
    if (!last) return;
    window.clearTimeout(last.timer);
    waiting.current = null;
    const run = ++runs.current;
    void save((current) => applyDraft(current, last.change, known)).then(() => {
      if (run === runs.current && !waiting.current) setDraft(NO_CHANGE);
    });
  };
  const latestFlush = useRef(flush);
  useEffect(() => { latestFlush.current = flush; });
  useEffect(() => () => latestFlush.current(), []);

  const change = (next: Partial<Draft>) => {
    setDraft((current) => merged(current, next));
    window.clearTimeout(waiting.current?.timer);
    waiting.current = { change: merged(waiting.current?.change ?? NO_CHANGE, next), timer: window.setTimeout(() => latestFlush.current(), SAVE_DELAY) };
  };
  const edit = (shared: Partial<ScrollingSettings>) => change({ shared });
  const editPeek = (peek: Peek | null) => {
    if (chosen) change({ own: { [chosen.id]: peek } });
    else if (peek !== null) edit({ peek });
  };
  const setSide = (side: PeekSide, value: number) => editPeek({ ...scrolling.peek, [side]: value });
  const choices = <T extends string>(options: { value: T; label: string }[]) => options.map(({ value, label }) => ({ value, label, disabled: locked }));
  const next = portrait
    ? { label: "With a display below", narrow: "The window below shortens, so it stays on its own display.", tuck: "The window below tucks behind and shows its bottom edge.", other: "In landscape, this is the display on the right." }
    : { label: "With a display on the right", narrow: "The right window narrows, so it stays on its own display.", tuck: "The right window tucks behind and shows its right side.", other: "In portrait, this is the display below." };

  return (
    <Dialog title="Edit scrolling" eyebrow="Layout and spacing" className="wp-big wp-look-dialog sc-dialog" onClose={onClose}
      below={<ScrollingPreview display={display} gaps={effectiveGaps(shown, display, known)} scrolling={scrolling} animates={animated && scrolling.animate} easing={tiling.animation?.easing ?? "ease-out"} />}
      footer={<><span className="why">Changes show on every Workspace using Scrolling as you make them.</span><button type="button" className="btn ink" onClick={onClose}>Done</button></>}>
      <div className="wp-look-scroll sc-fields">
        <section className="wp-look-section" aria-labelledby="sc-sides-title">
          <h3 id="sc-sides-title">Side windows</h3>
          <div className="set-group">
            <Row label="Display" text={chosen ? "How they sit and the main area are the same on every display." : undefined}>
              <Dropdown label="Display" className="fit" value={chosen?.id ?? EVERY_DISPLAY} disabled={disabled} onChange={setTarget}
                options={[{ value: EVERY_DISPLAY, label: "Every display" }, ...displays.map(({ id, name }) => ({ value: id, label: name }))]} />
            </Row>
            {chosen && <Row label="Own side windows" text={amounts ? undefined : `Uses the default, ${peekText(everywhere.peek, portrait)}.`}>
              <Switch label={`Own side windows on ${chosen.name}`} checked={amounts} disabled={disabled} onChange={(on) => editPeek(on ? asPeek(everywhere.peek) : null)} />
            </Row>}
            {amounts && <>
              {separate ? <>
                <AmountRow label={portrait ? "Show above" : "Show on the left"} value={scrolling.peek.left} disabled={disabled} onChange={(value) => setSide("left", value)} />
                <AmountRow label={portrait ? "Show below" : "Show on the right"} value={scrolling.peek.right} disabled={disabled} onChange={(value) => setSide("right", value)} />
              </> : <AmountRow label="Show on each side" value={scrolling.peek.left} disabled={disabled} onChange={editPeek} />}
              <Row label="Same on both sides" text={separate && scrolling.peek.left !== scrolling.peek.right ? "The main window sits off centre." : undefined}>
                <Switch label="Same on both sides" checked={!separate} disabled={disabled} onChange={(same) => editPeek(same ? scrolling.peek.left : scrolling.peek)} />
              </Row>
            </>}
          </div>
          <div className="set-group">
            <Row label="How they sit" text={sidePlacementText(scrolling.sides, portrait)}>
              <Segmented label="How they sit" size="sm" value={scrolling.sides} options={choices(SIDE_PLACEMENTS)} onChange={(sides) => edit({ sides })} />
            </Row>
            {scrolling.sides !== "fit" && <Row label={next.label} text={`${next[scrolling.shared]} ${next.other}`}>
              <Segmented label={next.label} size="sm" value={scrolling.shared} onChange={(shared) => edit({ shared })}
                options={choices<SharedEdge>([{ value: "narrow", label: "Narrow it" }, { value: "tuck", label: "Tuck it behind" }])} />
            </Row>}
          </div>
          {!chosen && own.length > 0 && <p className="ws-muted">{own.map(({ id, name, portrait: tall, peek }) => (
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
          <p className="ws-muted">Gaps are on Layout and spacing.</p>
        </section>
        {animated && <section className="wp-look-section" aria-labelledby="sc-animation-title">
          <h3 id="sc-animation-title">Animation</h3>
          <div className="set-group">
            <Row label="Animate scrolling">
              <Switch label="Animate scrolling" checked={scrolling.animate} disabled={disabled} onChange={(animate) => edit({ animate })} />
            </Row>
            {scrolling.animate && <>
              <Row label="Duration">
                <NumberField label="Scrolling duration" hideLabel unit="ms" max={MAX_ANIMATION_MS} value={scrolling.duration} disabled={disabled}
                  onCommit={(duration) => duration !== null && edit({ duration })} />
              </Row>
              <Row label="Easing" text="Retiling uses the same easing.">
                <Segmented<Easing> label="Easing" size="sm" value={tiling.animation?.easing ?? "ease-out"}
                  onChange={(easing) => void save((current) => ({ ...current, animation: { ...current.animation, easing } }))}
                  options={choices<Easing>([{ value: "ease-out", label: "Ease out" }, { value: "ease-in-out", label: "Ease in-out" }, { value: "linear", label: "Linear" }])} />
              </Row>
            </>}
          </div>
          {scrolling.animate && <StillNote />}
        </section>}
      </div>
    </Dialog>
  );
}
