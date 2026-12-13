import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { Fader, Switch } from "../app/controls";
import { hasMenuBar, useHost } from "../app/platform";
import { AiUsageChoices } from "../bar/AiUsageAccounts";
import type { BarPresetSummary, LayoutNoticeSettings, LayoutNoticeStyle, PresetProblem } from "../bar/api";
import BarPreview, { type BarNumbers } from "../bar/BarPreview";
import EditLook from "../bar/EditLook";
import { Icon } from "../app/icons";
import { DEFAULT_LAYOUT_NOTICE } from "../bar/notice/layoutNotice";
import { DEFAULT_PRESET, storedPreset } from "../bar/preset";
import { Card, PageHead } from "./PageParts";
import type { BarSettings } from "./useBarSettings";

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

function LayoutChanges({ value, onChange }: { value: LayoutNoticeSettings; onChange: (next: LayoutNoticeSettings) => void }) {
  const group = useId();
  return (
    <Card id="ws-bar-notice" title="Layout changes"
      tools={<Switch label="Show layout changes" checked={value.enabled} onChange={(enabled) => onChange({ ...value, enabled })} />}>
      <p className="ws-muted">Show the new layout at the notch when a Workspace changes layout.</p>
      {value.enabled && <>
        <fieldset className="wp-field ln-styles" role="radiogroup" aria-label="Style">
          <legend>Style</legend>
          <div className="ln-choices">
            {NOTICE_STYLES.map((style) => <label key={style.value} className="ln-choice">
              <NoticePicture style={style.value} />
              <span><input type="radio" name={group} aria-label={style.label} checked={value.style === style.value}
                onChange={() => onChange({ ...value, style: style.value })} />{style.label}</span>
            </label>)}
          </div>
          <small className="ws-muted">{NOTICE_STYLES.find((style) => style.value === value.style)?.text}</small>
        </fieldset>
      </>}
      <div hidden={!value.enabled}><StaysFor value={value.stayMs} onChange={(stayMs) => onChange({ ...value, stayMs })} /></div>
    </Card>
  );
}

function BarPresets({ presets, problems }: { presets: BarPresetSummary[]; problems: PresetProblem[] }) {
  return (
    <Card id="ws-bar-presets" title="Bar presets">
      <p className="ws-muted">Each display uses a preset. Add your own as files in the presets folder in the config folder.</p>
      {problems.map((problem) => <p key={problem.file} className="notice warn" role="status">
        <Icon name="info" /><span>Nimble skipped <b>presets/{problem.file}</b>: {problem.message}</span>
      </p>)}
      <ul className="wp-bar-presets" aria-label="Bar presets">
        {presets.map((preset) => <li key={preset.id}>
          {preset.name}{preset.builtIn && <span className="badge">Built-in</span>}
        </li>)}
      </ul>
    </Card>
  );
}

export default function BarPage({ bar, saveStatus, notched, readings, workspaces }: {
  bar: BarSettings;
  saveStatus: ReactNode;
  notched: boolean;
  readings: string[];
  workspaces: BarNumbers;
}) {
  const menuBar = hasMenuBar(useHost());
  const [editing, setEditing] = useState(false);
  const { status, look, save } = bar;
  const on = status?.enabled ?? false;
  const presets = status?.presets?.length ? status.presets : [{ name: look.name, readOnly: look.readOnly, values: storedPreset(DEFAULT_PRESET) }];
  return (
    <div className="wp-page">
      <PageHead title="Workspace bar" scope="Every display" saveStatus={saveStatus}
        sub={!status ? "Loading…" : on ? "On every display. Tiled windows leave room for it." : "Off. Windows use the full height of each display."}
        tools={<label className="ws-toggle wp-head-switch">
          <span aria-hidden="true">{on ? "On" : "Off"}</span>
          <Switch label="Show the Workspace bar" checked={on} disabled={!status} onChange={(enabled) => void save({ enabled })} />
        </label>} />
      <section className={`wp-bar-hero${status && !on ? " off" : ""}`} aria-label="Preview">
        <BarPreview values={look.values} notched={notched} readings={readings} workspaces={workspaces} />
        {status && !on && <span className="wp-bar-off">The Workspace bar is off</span>}
        {on && <div className="wp-bar-hero-tools">
          <span className="wp-bar-look-name">{look.name}{look.readOnly && <span className="badge">Read-only</span>}</span>
          <button type="button" className="btn sm" onClick={() => setEditing(true)}><Icon name="edit" />Customise…</button>
        </div>}
      </section>
      {menuBar && status && !status.menuBarAutoHide && <p className="notice info wp-bar-menu">
        <Icon name="info" />
        <span>To make room for the Workspace bar, set <b>Automatically hide and show the menu bar</b> to <b>Always</b> in System Settings.</span>
        <button type="button" className="btn sm" onClick={() => void save({ openMenuBarSettings: true })}>Open System Settings</button>
      </p>}
      <div className="wp-columns">
        <div className="wp-col">
          {on && status && <LayoutChanges value={status.layoutNotice ?? DEFAULT_LAYOUT_NOTICE} onChange={(layoutNotice) => void save({ layoutNotice })} />}
        </div>
        <div className="wp-col">
          <AiUsageChoices />
        </div>
      </div>
      {on && status?.barPresets && <BarPresets presets={status.barPresets} problems={status.presetProblems ?? []} />}
      {editing && <EditLook look={look} presets={presets} notched={notched} readings={readings} workspaces={workspaces} save={save}
        onClose={() => setEditing(false)} />}
    </div>
  );
}
