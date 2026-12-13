import { Segmented } from "../../app/controls";
import type { BarPosition, PresetSummary } from "../../bar/api";
import { OUTER_HINT, placeableAt, POSITION_NAME, POSITIONS } from "./words";

export default function PositionChoice({ preset, value, many, onChange }: {
  preset: PresetSummary | undefined;
  value: BarPosition;
  many: boolean;
  onChange: (position: BarPosition) => void;
}) {
  if (!preset) return null;
  if (preset.fixedPosition) return <span className="bp-pos"><span>Position</span><span className="wp-card-note">Set in the file</span></span>;
  const options = POSITIONS.filter((position) => preset.positions.includes(position) && (many || position !== "outer")).map((position) => ({
    value: position,
    label: POSITION_NAME[position],
    disabled: placeableAt(preset, position) ? undefined : preset.placeable[position]?.reason ?? "This desktop can’t place the bar here.",
    hint: position === "outer" ? OUTER_HINT : undefined,
  }));
  if (options.length < 2 && !options.some((option) => option.disabled)) {
    return <span className="wp-card-note">{options[0] ? `${options[0].label} only` : ""}</span>;
  }
  return (
    <span className="bp-pos">
      <span aria-hidden="true">Position</span>
      <Segmented<BarPosition> label="Position" size="sm" options={options} value={value} onChange={onChange} id="bp-position" />
    </span>
  );
}
