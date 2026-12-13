import { useState, type ReactNode } from "react";
import { Segmented, Switch } from "../app/controls";
import { hasMenuBar, useHost } from "../app/platform";
import { moveRadio } from "../app/radioGroup";
import { AiUsageChoices } from "../bar/AiUsageAccounts";
import type { LayoutNoticeSettings, LayoutNoticeStyle } from "../bar/api";
import BarPreview, { type BarNumbers } from "../bar/BarPreview";
import EditLook from "../bar/EditLook";
import { DEFAULT_LAYOUT_NOTICE, NOTICE_STAYS } from "../bar/notice/layoutNotice";
import { DEFAULT_PRESET, presetValues, storedPreset } from "../bar/preset";
import { arrangeWidgets, BAR_LAYOUTS, shownLayout } from "../bar/widgets";
import { Icon } from "../app/icons";
import type { NotConnected } from "./map/remembered";
import { plural, type Page } from "./page";
import { Card, PageHead, Pointer, RowSplit } from "./PageParts";
import type { BarLook, BarSettings } from "./useBarSettings";

const NOTICE_STYLES: { value: LayoutNoticeStyle; label: string; text: string }[] = [
  { value: "drop", label: "Drop", text: "A small tab drops from the notch with the new layout’s name." },
  { value: "bar", label: "In the bar", text: "The new layout briefly takes the place of the Workspace numbers." },
  { value: "all", label: "All layouts", text: "Tiles, Accordion, Scrolling and Zones drop from the notch with the new one marked." },
];

const CAPSULES = { grouped: "Grouped", separate: "Single", tray: "Tray", tabs: "Tabs" } as const;
const MARKERS = { pill: "A pill", ring: "A ring", bar: "A bar", dot: "A dot" } as const;

function lookText({ name, readOnly, values }: BarLook): string {
  if (readOnly) return `${name} is read-only. Open Edit look to duplicate it and make your own.`;
  return `${name} · ${values.theme === "black" ? "Black" : "Glass"} · ${CAPSULES[values.group]} capsules · ${MARKERS[values.cur]} marks the current Workspace`;
}

function LayoutChanges({ value, onChange }: { value: LayoutNoticeSettings; onChange: (next: LayoutNoticeSettings) => void }) {
  return (
    <Card id="ws-bar-notice" title="Layout changes"
      tools={<Switch label="Show layout changes" checked={value.enabled} onChange={(enabled) => onChange({ ...value, enabled })} />}>
      <p className="ws-muted">Show the new layout at the notch when a Workspace changes layout.</p>
      {value.enabled && <div className="wp-two">
        <div className="wp-field"><span>Style</span>
          <Segmented<LayoutNoticeStyle> label="Style" size="sm" value={value.style} options={NOTICE_STYLES} onChange={(style) => onChange({ ...value, style })} />
          <small className="ws-muted">{NOTICE_STYLES.find((style) => style.value === value.style)?.text}</small>
        </div>
        <div className="wp-field"><span>Stays for</span>
          <Segmented label="Stays for" size="sm" value={String(value.stayMs)} options={NOTICE_STAYS.map((ms) => ({ value: String(ms), label: `${ms / 1000} s` }))}
            onChange={(stayMs) => onChange({ ...value, stayMs: Number(stayMs) })} />
        </div>
      </div>}
    </Card>
  );
}

export default function BarPage({ bar, saveStatus, notched, readings, workspaces, away, onOpen }: {
  bar: BarSettings;
  saveStatus: ReactNode;
  notched: boolean;
  readings: string[];
  workspaces: BarNumbers;
  away: NotConnected[];
  onOpen: (page: Page) => void;
}) {
  const menuBar = hasMenuBar(useHost());
  const [editing, setEditing] = useState(false);
  const { status, look, save } = bar;
  const on = status?.enabled ?? false;
  const presets = status?.presets?.length ? status.presets : [{ name: look.name, readOnly: look.readOnly, values: storedPreset(DEFAULT_PRESET) }];
  const lookStop = presets.some(({ name }) => name === look.name) ? look.name : presets[0].name;
  const display = <span className="nv-icon"><Icon name="display" /></span>;
  return (
    <div className="wp-page">
      <PageHead title="Workspace bar" scope="Every display" saveStatus={saveStatus} />
      <section className={`wp-bar-hero${status && !on ? " off" : ""}`} aria-label="Preview">
        <BarPreview values={look.values} notched={notched} readings={readings} workspaces={workspaces} />
        {status && !on && <span className="wp-bar-off">The Workspace bar is off</span>}
      </section>
      <div className="wp-columns">
        <div className="wp-col">
          <Card id="ws-bar-on" title="Show the Workspace bar"
            tools={<Switch label="Show the Workspace bar" checked={on} disabled={!status} onChange={(enabled) => void save({ enabled })} />}>
            <p className="ws-muted">{!status ? "Loading…" : on ? "On every display. Tiled windows leave room for it." : "Off. Windows use the full height of each display."}</p>
            {menuBar && status && !status.menuBarAutoHide && <RowSplit title="Hide the macOS menu bar"
              hint={<>In System Settings, set <b>Automatically hide and show the menu bar</b> to <b>Always</b>.</>}>
              <button type="button" className="btn sm" onClick={() => void save({ openMenuBarSettings: true })}>Open System Settings</button>
            </RowSplit>}
          </Card>
          {on && <Card id="ws-bar-look" title="Look" tools={<button type="button" className="btn ink sm" onClick={() => setEditing(true)}>Edit look…</button>}>
            <div className="wp-looks" role="radiogroup" aria-label="Look" onKeyDown={moveRadio}>
              {presets.map((preset) => (
                <button key={preset.name} type="button" role="radio" className="wp-look" aria-checked={preset.name === look.name} tabIndex={preset.name === lookStop ? 0 : -1} aria-label={preset.name}
                  onClick={() => { if (preset.name !== look.name) void save({ preset: { select: preset.name } }); }}>
                  <span className="wp-look-pv"><BarPreview values={presetValues(preset.values)} notched={notched} readings={readings} workspaces={workspaces} size="thumb" /></span>
                  <span className="wp-look-name">{preset.name}{preset.readOnly && <span className="badge">Read-only</span>}</span>
                </button>
              ))}
            </div>
            <p className="ws-muted">{lookText(look)}</p>
          </Card>}
          {on && status && <LayoutChanges value={status.layoutNotice ?? DEFAULT_LAYOUT_NOTICE} onChange={(layoutNotice) => void save({ layoutNotice })} />}
        </div>
        <div className="wp-col">
          {on && status && <Card id="ws-bar-displays" title="Layout and readings" note="Set on each display">
            <ul className="wp-ptrs">
              {status.displays.map(({ id, name, layout, widgets }) => (
                <Pointer key={id} lead={display} name={name} onOpen={() => onOpen({ kind: "displays", display: id, part: "bar" })}
                  detail={`${BAR_LAYOUTS.find((entry) => entry.value === shownLayout(layout))?.label ?? "Notch tab"} · ${plural(arrangeWidgets(widgets).filter((widget) => widget.enabled).length, "reading")}`} />
              ))}
              {away.filter((entry) => entry.bar).map(({ id, name }) => (
                <Pointer key={id} lead={display} name={name} detail="Not connected · own layout and readings" onOpen={() => onOpen({ kind: "displays", display: id })} />
              ))}
            </ul>
          </Card>}
          <AiUsageChoices />
        </div>
      </div>
      {editing && <EditLook look={look} presets={presets} notched={notched} readings={readings} workspaces={workspaces} save={save}
        onClose={() => setEditing(false)} />}
    </div>
  );
}
