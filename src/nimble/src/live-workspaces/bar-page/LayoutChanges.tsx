import { useEffect, useId, useRef, useState } from "react";
import { Fader, Switch } from "../../app/controls";
import Dialog from "../../app/Dialog";
import { decimal } from "../../app/format";
import type { LayoutNoticeSettings, LayoutNoticeStyle } from "../../bar/api";
import SettingRow from "../themes-page/SettingRow";

const NOTICE_STYLES: { value: LayoutNoticeStyle; label: string; text: string }[] = [
  { value: "drop", label: "Drop", text: "A small tab drops from the notch with the new layout’s name." },
  { value: "bar", label: "In the bar", text: "The new layout briefly takes the place of the Workspace numbers." },
  { value: "all", label: "All layouts", text: "The layouts you cycle through drop from the notch with the new one marked." },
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
  const [open, setOpen] = useState(false);
  const style = NOTICE_STYLES.find((entry) => entry.value === value.style) ?? NOTICE_STYLES[0];
  return (
    <>
      <SettingRow title="Layout changes" picture={<NoticePicture style={value.style} />}
        line={value.enabled ? `${style.label} · stays ${decimal(value.stayMs / 1000, 1)} s` : "Off"}>
        <button type="button" className="btn sm" aria-label="Change layout changes" aria-haspopup="dialog" onClick={() => setOpen(true)}>Change…</button>
        <Switch label="Show layout changes" checked={value.enabled} onChange={(enabled) => onChange({ ...value, enabled })} />
      </SettingRow>
      {open && <Dialog eyebrow="Workspace bar" title="Layout changes" className="ws-dialogue bp-notice-dialog" onClose={() => setOpen(false)}
        footer={<button type="button" className="btn ink" onClick={() => setOpen(false)}>Done</button>}>
        <div className="dlg-body bp-notice">
          <fieldset className="ln-choices" role="radiogroup" aria-label="Style">
            <legend className="visually-hidden">Style</legend>
            {NOTICE_STYLES.map((entry) => <label key={entry.value} className="ln-choice">
              <NoticePicture style={entry.value} />
              <span><input type="radio" name={group} aria-label={entry.label} checked={value.style === entry.value}
                onChange={() => onChange({ ...value, style: entry.value })} />{entry.label}</span>
            </label>)}
          </fieldset>
          <StaysFor value={value.stayMs} onChange={(stayMs) => onChange({ ...value, stayMs })} />
          <p className="bp-foot">{style.text} Shows on a bar at the top or bottom, not on one down the side.</p>
        </div>
      </Dialog>}
    </>
  );
}
