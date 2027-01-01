import { useState } from "react";
import { Switch } from "../../app/controls";
import { useHost } from "../../app/platform";
import type { FocusOverrides, PresetSummary, ThemeFocus } from "../../bar/api";
import { canDraw, effectiveFocus, focusSummary, thumbWidth, type HighlightSettings, type HighlightSwitches } from "../../focus/highlight";
import Mark from "../../focus/Mark";
import { useHighlight } from "../../focus/useHighlight";
import { useHighlightSupport } from "../../focus/useHighlightSupport";
import FocusDialog from "./dialogs/FocusDialog";
import { UndoButton } from "./SectionHead";
import SettingRow from "./SettingRow";
import { newVisit, switchesBefore, type Undo } from "./useChanges";

const WINDOW = { x: 18, y: 10, width: 42, height: 24 };

function FocusPicture({ focus, on }: { focus: ThemeFocus; on: boolean }) {
  const { platform } = useHost();
  const look = effectiveFocus(focus);
  const small = { ...look, width: thumbWidth(look.width), roundness: look.roundness === "auto" ? 5 : Math.round(look.roundness / 3) };
  return (
    <span className="tp-pic focus-thumb" aria-hidden="true">
      <span className="focus-window" style={{ left: WINDOW.x, top: WINDOW.y, width: WINDOW.width, height: WINDOW.height, borderRadius: small.roundness }} />
      {on && <Mark look={small} accent={focus.accent} rect={WINDOW} platform={platform} />}
    </span>
  );
}

export default function FocusRow({ theme, focus, undo, onChange, onSwitches }: {
  theme: PresetSummary;
  focus: ThemeFocus;
  undo?: Undo;
  onChange: (overrides: FocusOverrides, text: string, visit?: number) => void;
  onSwitches: (before: Partial<HighlightSwitches>, after: HighlightSwitches, saving: Promise<boolean>, visit: number) => void;
}) {
  const support = useHighlightSupport();
  const [highlight, save] = useHighlight();
  const [visit, setVisit] = useState<number | null>(null);
  const changes = Object.keys(focus.overrides).length;
  const drawn = canDraw(support);
  const saveInVisit = (next: HighlightSettings) => {
    const before = switchesBefore(highlight, next);
    const saving = save(next);
    if (before && visit !== null) onSwitches(before, next, saving, visit);
    return saving;
  };
  return (
    <>
      <SettingRow title="Window focus" tag={changes ? `${changes} changed` : `From ${theme.name}`} changed={changes > 0}
        line={!drawn ? "Your desktop draws its own. Change… has the settings to copy." : highlight.enabled ? focusSummary(effectiveFocus(focus)) : "Off"}
        picture={<FocusPicture focus={focus} on={highlight.enabled && drawn} />}>
        {undo && <UndoButton undo={undo} />}
        {changes > 0 && <button type="button" className="link-btn" aria-label="Reset window focus" onClick={(event) => {
          event.currentTarget.closest("section")?.focus({ preventScroll: true });
          onChange({}, `${theme.name} uses its own window focus again.`);
        }}>Reset</button>}
        <button type="button" className="btn sm" aria-label="Change window focus" aria-haspopup="dialog" onClick={() => setVisit(newVisit())}>Change…</button>
        <Switch label="Window focus" checked={highlight.enabled && drawn} disabled={!drawn} onChange={(enabled) => void save({ ...highlight, enabled })} />
      </SettingRow>
      {visit !== null && <FocusDialog theme={theme} focus={focus} highlight={highlight} onHighlight={saveInVisit} onClose={() => setVisit(null)}
        onChange={(overrides) => onChange(overrides, `${theme.name}’s window focus changed.`, visit)} />}
    </>
  );
}
