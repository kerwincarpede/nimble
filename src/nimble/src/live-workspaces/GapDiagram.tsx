import { NumberField } from "./SetupControls";
import type { Gaps } from "./tiling";
import "./map/map.css";

export default function GapDiagram({ name, label, values, shared, disabled, onCommit }: {
  name: string;
  label: string;
  values: Partial<Gaps>;
  shared: Gaps;
  disabled?: boolean;
  onCommit: (key: keyof Gaps, value: number | null) => void;
}) {
  const field = (key: keyof Gaps, text: string) => (
    <NumberField label={text} accessibleName={`${name} ${text}`} unit="" optional bold={values[key] !== undefined}
      value={values[key]} placeholder={shared[key]} disabled={disabled} onCommit={(value) => onCommit(key, value)} />
  );
  return (
    <div className="ws-gap-diagram" role="group" aria-label={label}>
      <div className="ws-gap-edge top">{field("top", "Top")}</div>
      <div className="ws-gap-edge left">{field("left", "Left")}</div>
      <div className="ws-gap-screen">
        <span className="ws-gap-tile first" aria-hidden="true" />
        <div className="ws-gap-between across">{field("horizontal", "Side by side")}</div>
        <span className="ws-gap-tile upper" aria-hidden="true" />
        <div className="ws-gap-between down">{field("vertical", "Stacked")}</div>
        <span className="ws-gap-tile lower" aria-hidden="true" />
      </div>
      <div className="ws-gap-edge right">{field("right", "Right")}</div>
      <div className="ws-gap-edge bottom">{field("bottom", "Bottom")}</div>
    </div>
  );
}
