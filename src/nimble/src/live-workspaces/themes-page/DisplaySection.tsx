import type { ConfigureId } from "./dialogs/WidgetsDialog";
import { useState } from "react";
import { createPortal } from "react-dom";
import { Segmented } from "../../app/controls";
import Dropdown from "../../app/Dropdown";
import { Icon } from "../../app/icons";
import type { BarDisplayRequest, BarDisplayStatus, BarPosition, BarSettingsStatus, CapsuleId, NotchChoice, PresetSummary } from "../../bar/api";
import { widgetById } from "../../bar/widgets";
import { widgetsOf } from "../bar-page/arrangement";
import PositionChoice from "../bar-page/PositionChoice";
import { positionPhrase, presetName, shownPosition, unoffered, zonesText } from "../bar-page/words";
import type { NotConnected } from "../map/remembered";
import { DisplayHead } from "../PageParts";
import WidgetsDialog from "./dialogs/WidgetsDialog";
import { UndoButton } from "./SectionHead";
import SettingRow from "./SettingRow";
import { newVisit, type Undo } from "./useChanges";

const SEGMENTS = 3;
const NOTCHES: { value: NotchChoice; label: string }[] = [
  { value: "automatic", label: "Automatic" },
  { value: "notch", label: "Notch" },
  { value: "none", label: "No notch" },
];
const NOT_AT_TOP = "Only for a bar at the top.";

function displayTags(display: BarDisplayStatus, many: boolean): { label: string }[] {
  return [
    many && display.main && "Main",
    display.builtIn ? "Built-in" : "External",
    display.notched && "Notch",
    display.kind === "ultrawide" && "Ultrawide",
  ].filter((label): label is string => !!label).map((label) => ({ label }));
}

export type DisplayChange = Omit<BarDisplayRequest, "id">;

function notchLine({ name, notch, notched }: BarDisplayStatus): string {
  if (notch === "automatic") return `${notched ? "Found a notch" : "No notch found"} on ${name}.`;
  if (notch === "notch") return notched ? `Keeps clear of the notch on ${name}.` : "Draws a notch and keeps the middle clear.";
  return notched ? "The middle of the bar may sit behind the camera." : "Uses the full width of the bar.";
}

interface Arranging {
  visit: number;
  display: string;
  configure?: ConfigureId;
}

function Connected({ display, status, theme, arranging, onArranging, onChange }: {
  display: BarDisplayStatus;
  status: BarSettingsStatus;
  theme?: PresetSummary;
  arranging: Arranging | null;
  onArranging: (next: Arranging | null) => void;
  onChange: (change: DisplayChange, undo: DisplayChange, text: string, visit?: number) => void;
}) {
  const many = status.displays.length > 1;
  const { name, whatShows, whatShowsDiffers, using, notch } = display;
  const themeName = presetName(status.presets, status.theme);
  const shown = whatShows.filter((row) => row.enabled && status.capsules.includes(row.id)).length;
  const bars = display.bars.length ? display.bars : display.previews[status.theme] ?? [];
  const top = using.side === "top";
  const widgetsBack: DisplayChange = whatShowsDiffers || whatShows.some((row) => row.saved) ? { widgets: widgetsOf(whatShows) } : { resetWidgets: true };
  const reset = (opened?: number) => onChange({ resetWidgets: true }, widgetsBack, `${name} shows ${themeName}’s widgets again.`, opened);
  const displays = status.displays.map(({ id, name: shown }) => ({ id, name: shown }));
  const showOn = (capsule: CapsuleId, target: string | null, opened?: number) => {
    const onlyOn = whatShows.find((row) => row.id === capsule)?.onlyOn;
    const before = onlyOn ? onlyOn.id ?? onlyOn.value : null;
    const label = widgetById(capsule).label;
    const where = target && (displays.find(({ id }) => id === target)?.name ?? target);
    onChange({ widgetDisplay: { widget: capsule, display: target } }, { widgetDisplay: { widget: capsule, display: before } },
      where ? `${label} shows only on ${where}.` : `${label} shows on every display.`, opened);
  };
  return (
    <div className="tp-rows">
      {display.fallback && <p className="notice warn" role="status"><Icon name="warn" /><span>{display.fallback}</span></p>}
      <SettingRow title="Widgets" tag={whatShowsDiffers ? "Changed" : undefined} changed line={`${shown} shown · ${zonesText(display)}`}>
        {whatShowsDiffers && <button type="button" className="link-btn" aria-label="Reset widgets" onClick={(event) => {
          event.currentTarget.closest("section")?.focus({ preventScroll: true });
          reset();
        }}>Reset</button>}
        <button type="button" className="btn sm" aria-label="Arrange widgets" aria-haspopup="dialog" onClick={() => onArranging({ visit: newVisit(), display: display.id })}>Arrange…</button>
      </SettingRow>
      <SettingRow title="Position" line={theme && unoffered(theme, many)}>
        <PositionChoice preset={theme} value={shownPosition(display, many)} many={many} onChange={(position: BarPosition) => {
          if (position !== using.position) onChange({ position }, { position: using.position }, `${name} has its bar ${positionPhrase(position)}.`);
        }} />
      </SettingRow>
      <SettingRow title="Notch" line={top ? notchLine(display) : NOT_AT_TOP}>
        <Segmented<NotchChoice> label="Notch" size="sm" value={notch} options={NOTCHES.map((option) => ({ ...option, disabled: top ? undefined : NOT_AT_TOP }))}
          onChange={(next) => {
            if (next !== notch) onChange({ notch: next }, { notch }, `Notch on ${name}: ${NOTCHES.find(({ value }) => value === next)?.label}.`);
          }} />
      </SettingRow>
      {arranging && createPortal(<WidgetsDialog display={{ ...display, bars }} themeName={themeName} capsules={status.capsules} displays={displays} configure={arranging.configure} onClose={() => onArranging(null)}
        onArrange={(widgets) => onChange({ widgets }, widgetsBack, `${name}’s widgets changed.`, arranging.visit)}
        onShowOn={(capsule, target) => showOn(capsule, target, arranging.visit)} onReset={() => reset(arranging.visit)} />, document.body)}
    </div>
  );
}

export default function DisplaySection({ status, display, gone, away, theme, undo, configure, onSelect, onChange, onForget }: {
  status: BarSettingsStatus;
  display?: BarDisplayStatus;
  gone?: NotConnected;
  away: NotConnected[];
  theme?: PresetSummary;
  undo?: Undo;
  configure?: ConfigureId;
  onSelect: (id: string) => void;
  onChange: (change: DisplayChange, undo: DisplayChange, text: string, visit?: number) => void;
  onForget: (id: string) => void;
}) {
  const [arranging, setArranging] = useState<Arranging | null>(() => configure && display ? { visit: newVisit(), display: display.id, configure } : null);
  const choices = [...status.displays, ...away].map(({ id, name }) => ({ value: id, label: name }));
  const value = display?.id ?? gone?.id ?? "";
  const many = status.displays.length > 1;
  return (
    <section id="ws-theme-display" tabIndex={-1} className="tp-section" aria-label="What each display shows">
      {choices.length > 1 && <div className="tp-pick">
        {choices.length > SEGMENTS ? <Dropdown label="Display" className="tp-display" value={value} options={choices} onChange={onSelect} />
          : <Segmented<string> label="Display" size="sm" options={choices} value={value} onChange={onSelect} />}
      </div>}
      <div className="tp-side-head">
        {display && <DisplayHead id="ws-theme-display-title" name={display.name} size={`${display.size[0]} × ${display.size[1]}`} tags={displayTags(display, many)} />}
        {gone && <DisplayHead id="ws-theme-display-title" name={gone.name} tags={[{ label: "Not connected", warn: true }]} />}
        {undo && <UndoButton undo={undo} />}
      </div>
      {display && <Connected key={display.id} display={display} status={status} theme={theme} onChange={onChange}
        arranging={arranging?.display === display.id ? arranging : null} onArranging={setArranging} />}
      {gone && <div className="tp-rows">
        <SettingRow title="Saved settings" line={gone.bar
          ? `Nimble keeps ${gone.name}’s widgets, bar position and notch, and uses them again when it reconnects.`
          : `${gone.name} has nothing of its own saved. It uses the theme’s own settings when it reconnects.`}>
          {gone.bar && <button type="button" className="btn sm" onClick={(event) => {
            event.currentTarget.closest("section")?.focus({ preventScroll: true });
            onForget(gone.id);
          }}>Forget its bar settings</button>}
        </SettingRow>
      </div>}
    </section>
  );
}
