import { useEffect, useId, useRef, useState } from "react";
import { Fader, Switch } from "../../app/controls";
import type { LayoutNoticeSettings, LayoutNoticeStyle } from "../../bar/api";
import { Card } from "../PageParts";

const NOTICE_STYLES: { value: LayoutNoticeStyle; label: string; text: string }[] = [
  { value: "drop", label: "Drop", text: "A small tab drops from the notch with the new layout’s name." },
  { value: "bar", label: "In the bar", text: "The new layout briefly takes the place of the Workspace numbers." },
  { value: "all", label: "All layouts", text: "Tiles, Accordion, Scrolling and Zones drop from the notch with the new one marked." },
];

const GLYPHS = ["tiles", "accordion", "scrolling", "zones"] as const;

function NoticePicture({ style }: { style: LayoutNoticeStyle }) {
  const glyph = (layout: string, on = false) => <i key={layout} className={`ln-glyph ${layout}${on ? " on" : ""}`}><b /><b /></i>;
  return <span className={`ln-pic ${style}`} aria-hidden="true">
    {style === "bar"
      ? <span className="ln-bar"><span className="ln-dots" /><span className="ln-name">{glyph("tiles", true)}Tiles</span><span className="ln-dots" /></span>
      : <span className="ln-notch" />}
    {style === "drop" && <span className="ln-tab">{glyph("tiles", true)}Tiles</span>}
    {style === "all" && <span className="ln-tab wide">{GLYPHS.map((layout, index) => glyph(layout, index === 0))}</span>}
  </span>;
}

const STAY = { min: 500, max: 5000, step: 100 };
const STAY_SAVE_DELAY = 300;

function StaysFor({ value, onChange }: { value: number; onChange: (stayMs: number) => void }) {
  const [draft, setDraft] = useState<number | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const pending = useRef<number | null>(null);
  const commit = useRef(onChange);
  useEffect(() => { commit.current = onChange; });
  useEffect(() => () => {
    window.clearTimeout(timer.current);
    if (pending.current !== null) commit.current(pending.current);
  }, []);
  const change = (stayMs: number) => {
    setDraft(stayMs);
    pending.current = stayMs;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      pending.current = null;
      setDraft(null);
      commit.current(stayMs);
    }, STAY_SAVE_DELAY);
  };
  return <div className="wp-field ln-stays"><span>Stays for</span>
    <Fader label="Stays for" min={STAY.min} max={STAY.max} step={STAY.step} tick={500} major={1000}
      value={Math.min(STAY.max, Math.max(STAY.min, draft ?? value))} onChange={change} />
  </div>;
}

export default function LayoutChanges({ value, onChange }: { value: LayoutNoticeSettings; onChange: (next: LayoutNoticeSettings) => void }) {
  const group = useId();
  return (
    <Card id="ws-bar-notice" title="Layout changes" note="Every display" className="bp-notice"
      tools={<Switch label="Show layout changes" checked={value.enabled} onChange={(enabled) => onChange({ ...value, enabled })} />}>
      <div className="bp-notice-body">
        <div className="bp-notice-main">
          <p className="ws-muted">Show the new layout at the notch when a Workspace changes layout.</p>
          {value.enabled && <fieldset className="wp-field ln-styles" role="radiogroup" aria-label="Style">
            <legend className="visually-hidden">Style</legend>
            <div className="ln-choices">
              {NOTICE_STYLES.map((style) => <label key={style.value} className="ln-choice">
                <NoticePicture style={style.value} />
                <span><input type="radio" name={group} aria-label={style.label} checked={value.style === style.value}
                  onChange={() => onChange({ ...value, style: style.value })} />{style.label}</span>
              </label>)}
            </div>
            <small className="ws-muted">{NOTICE_STYLES.find((style) => style.value === value.style)?.text}</small>
          </fieldset>}
        </div>
        <div className="bp-notice-side" hidden={!value.enabled}>
          <StaysFor value={value.stayMs} onChange={(stayMs) => onChange({ ...value, stayMs })} />
          <small className="ws-muted">Shows on displays whose preset has a notch or a tab, such as Nimble.</small>
        </div>
      </div>
    </Card>
  );
}
