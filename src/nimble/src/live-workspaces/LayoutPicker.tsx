import { useId } from "react";
import type { WorkspaceLayout } from "./api";
import { LAYOUT_CHOICES } from "./tiling";
import { layoutTitle } from "./zones/settings";

type Props = {
  label: string;
  disabled?: boolean;
  compact?: boolean;
  onZones?: () => void;
} & ({
  inherited?: undefined;
  value: WorkspaceLayout;
  onChange: (value: WorkspaceLayout) => void;
} | {
  inherited: { title: string; layout: WorkspaceLayout };
  value: WorkspaceLayout | null;
  onChange: (value: WorkspaceLayout | null) => void;
});

export default function LayoutPicker(props: Props) {
  const group = useId();
  const { inherited, value, disabled, label, compact } = props;
  return (
    <fieldset className={`ws-choices ws-layout-options${compact ? " compact" : ""}`} role="radiogroup" aria-label={label} disabled={disabled}>
      {inherited && <label className="ws-choice ws-layout-inherit">
        <input type="radio" name={group} checked={value === null} onChange={() => props.onChange(null)} />
        <strong>{inherited.title} · {layoutTitle(inherited.layout)}</strong>
      </label>}
      {LAYOUT_CHOICES.map((choice) => <label key={choice.value} className="ws-choice ws-layout-tile">
        <span className={`ws-layout-preview ${choice.value}`} aria-hidden="true"><i /><i /><i /></span>
        <input type="radio" name={group} aria-label={choice.title} aria-describedby={compact ? undefined : `${group}-${choice.value}`}
          disabled={choice.value === "zones" && !props.onZones} checked={value === choice.value}
          onChange={() => choice.value === "zones" ? props.onZones?.() : props.onChange(choice.value)}
          onClick={choice.value === "zones" && value === "zones" ? props.onZones : undefined} />
        <strong>{choice.title}</strong>{!compact && <small id={`${group}-${choice.value}`}>{choice.text}</small>}
      </label>)}
    </fieldset>
  );
}
