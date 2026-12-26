import { useId } from "react";
import Disclosure from "../app/Disclosure";
import { WholeNumberInput } from "../runtime/TargetFields";
import type { Placement, RelativeRect } from "./api";
import { LAYOUT_PRESETS, presetOf, updateRectField } from "./layouts";

function PresetIcon({ rect }: { rect: RelativeRect }) {
  return (
    <svg viewBox="0 0 28 18" aria-hidden="true">
      <rect x=".75" y=".75" width="26.5" height="16.5" rx="2" fill="none" stroke="currentColor" strokeWidth="1.2" opacity=".5" />
      <rect x={2 + rect.x * 0.24} y={2 + rect.y * 0.14} width={Math.max(rect.width * 0.24 - 0.6, 1)} height={Math.max(rect.height * 0.14 - 0.6, 1)} rx="1" fill="currentColor" />
    </svg>
  );
}

export function PlacementPresets({ placement, disabled = false, onChange }: {
  placement: Placement | null;
  disabled?: boolean;
  onChange: (patch: Partial<Placement>) => void;
}) {
  return (
    <div className="presets" role="group" aria-label="Where the window goes">
      {LAYOUT_PRESETS.map((preset) => (
        <button key={preset.name} type="button" className="preset" aria-label={preset.name} title={preset.name}
          disabled={!placement || disabled} aria-pressed={!!placement && presetOf(placement.rect)?.name === preset.name}
          onClick={() => onChange({ rect: preset.rect })}>
          <PresetIcon rect={preset.rect} />
        </button>
      ))}
    </div>
  );
}

export function ExactPosition({ placement, name, disabled = false, onChange, onRemove }: {
  placement: Placement;
  name: string;
  disabled?: boolean;
  onChange: (patch: Partial<Placement>, quiet?: boolean) => void;
  onRemove: () => void;
}) {
  const id = useId();
  return (
    <Disclosure className="exact-box" title={`Exact position for ${name}`}>
      <div className="exact">
        {(["x", "y", "width", "height"] as const).map((field) => (
          <div className="field" key={field}>
            <label htmlFor={`${id}-${field}`}>{{ x: "Left %", y: "Top %", width: "Width %", height: "Height %" }[field]}</label>
            <WholeNumberInput id={`${id}-${field}`} min={field === "x" || field === "y" ? 0 : 1} max={100}
              disabled={disabled} value={placement.rect[field]}
              onChange={(value) => onChange({ rect: updateRectField(placement.rect, field, value) }, true)} />
          </div>
        ))}
        <div className="field wide">
          <label htmlFor={`${id}-title`}>Window title (optional)</label>
          <input id={`${id}-title`} type="text" disabled={disabled} value={placement.title} placeholder="Leave empty when the app has one window"
            autoComplete="off" spellCheck={false} onChange={(event) => onChange({ title: event.target.value }, true)} />
        </div>
        <div className="wide row">
          <button type="button" className="btn sm" onClick={onRemove}>Remove from this layout</button>
        </div>
      </div>
    </Disclosure>
  );
}
