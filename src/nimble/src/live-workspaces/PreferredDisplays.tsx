import { useId } from "react";
import Dropdown from "../app/Dropdown";
import { Switch } from "../app/controls";
import PreferenceList from "../app/PreferenceList";
import type { KnownDisplay } from "./api";
import { RowSplit } from "./PageParts";
import { added, swapped } from "./preferences";
import { displayName, displayPreference, MAIN_DISPLAY, matchDisplay, type Displays } from "./presentation";

export default function PreferredDisplays({ value, displays, known, disabled, onlyWhenConnected, onChange, onOnlyWhenConnected }: {
  value: string[];
  displays: Displays;
  known: KnownDisplay[];
  disabled?: boolean;
  onlyWhenConnected: boolean;
  onChange: (displays: string[]) => void;
  onOnlyWhenConnected: (on: boolean) => void;
}) {
  const id = useId();
  const gone = known.filter((display) => !displays.some((live) => live.id === display.id))
    .map((display) => ({ ...display, primary: false, workArea: { x: 0, y: 0, width: 0, height: 0 } }));
  const everyone = [...displays, ...gone];
  const inUse = value.find((wanted) => matchDisplay(wanted, displays));
  const entries = value.map((wanted) => {
    const live = matchDisplay(wanted, displays);
    const last = wanted === MAIN_DISPLAY;
    const name = last ? displayName(wanted) : live?.name ?? matchDisplay(wanted, gone)?.name ?? displayName(wanted);
    return { key: wanted, name, last, detail: !live ? "Not connected" : wanted === inUse ? "In use" : undefined };
  });
  const listed = new Set(value.filter((wanted) => wanted !== MAIN_DISPLAY).map((wanted) => (matchDisplay(wanted, displays) ?? matchDisplay(wanted, gone))?.id));
  const hasMain = value.includes(MAIN_DISPLAY);
  const choices = [
    ...(hasMain ? [] : [{ value: MAIN_DISPLAY, label: displayName(MAIN_DISPLAY), detail: "Whichever is main" }]),
    ...everyone.filter((display) => !listed.has(display.id)).map((display) => ({
      value: displayPreference(display, everyone),
      label: display.name,
      detail: display.primary ? "Main now" : gone.some((entry) => entry.id === display.id) ? "Not connected" : undefined,
    })),
  ];
  const hides = onlyWhenConnected && value.length > 0 && !hasMain;
  return (
    <PreferenceList id={id} className="ws-field ws-preferred" entries={entries} disabled={disabled}
      empty={<small className="ws-muted">Main display, whichever that is.</small>}
      onReorder={(from, to) => onChange(swapped(value, from, to))}
      onRemove={(index) => onChange(value.filter((_, at) => at !== index))}>
      {choices.length > 0 && <Dropdown label="Add preferred display" value="" disabled={disabled} placeholder="Add preferred display…"
        options={choices} onChange={(display) => onChange(added(value, display))} />}
      {value.some((display) => display !== MAIN_DISPLAY) && <small className="ws-muted">Uses the first one that’s connected{hasMain || hides ? "." : ", or the main display if none is."}</small>}
      <RowSplit title="Only show when one of these is connected" hint={!onlyWhenConnected ? "Saved on this computer."
        : hides ? "While none is, it stays on the main display until it’s empty and you’ve left it, then hides."
          : `Does nothing while the list ${hasMain ? "includes Main display" : "is empty"}.`}>
        <Switch label="Only show when one of these is connected" checked={onlyWhenConnected} disabled={disabled} onChange={onOnlyWhenConnected} />
      </RowSplit>
    </PreferenceList>
  );
}
