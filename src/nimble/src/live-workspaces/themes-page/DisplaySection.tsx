import { Segmented } from "../../app/controls";
import Dropdown from "../../app/Dropdown";
import { Icon } from "../../app/icons";
import type { BarDisplayRequest, BarDisplayStatus, BarPosition, BarSettingsStatus, NotchChoice, PresetSummary } from "../../bar/api";
import PositionChoice from "../bar-page/PositionChoice";
import { positionPhrase, shownPosition, unoffered } from "../bar-page/words";
import type { NotConnected } from "../map/remembered";
import { DisplayHead } from "../PageParts";
import { UndoButton } from "./SectionHead";
import SettingRow from "./SettingRow";
import type { Undo } from "./useChanges";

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

function Connected({ display, status, theme, onChange }: {
  display: BarDisplayStatus;
  status: BarSettingsStatus;
  theme?: PresetSummary;
  onChange: (change: DisplayChange, undo: DisplayChange, text: string, visit?: number) => void;
}) {
  const many = status.displays.length > 1;
  const { name, using, notch } = display;
  const top = using.side === "top";
  return (
    <div className="tp-rows">
      {display.fallback && <p className="notice warn" role="status"><Icon name="warn" /><span>{display.fallback}</span></p>}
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
    </div>
  );
}

export default function DisplaySection({ status, display, gone, away, theme, undo, onSelect, onChange, onForget }: {
  status: BarSettingsStatus;
  display?: BarDisplayStatus;
  gone?: NotConnected;
  away: NotConnected[];
  theme?: PresetSummary;
  undo?: Undo;
  onSelect: (id: string) => void;
  onChange: (change: DisplayChange, undo: DisplayChange, text: string, visit?: number) => void;
  onForget: (display: NotConnected) => void;
}) {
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
      {display && <Connected key={display.id} display={display} status={status} theme={theme} onChange={onChange} />}
      {gone && <div className="tp-rows">
        <SettingRow title="Saved settings" line={gone.bar
          ? `Nimble keeps ${gone.name}’s widgets, bar position and notch, and uses them again when it reconnects.`
          : `${gone.name} has nothing of its own saved. It uses the theme’s own settings when it reconnects.`}>
          {gone.bar && <button type="button" className="btn sm" onClick={(event) => {
            event.currentTarget.closest("section")?.focus({ preventScroll: true });
            onForget(gone);
          }}>Forget its bar settings</button>}
        </SettingRow>
      </div>}
    </section>
  );
}
