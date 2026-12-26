import { useId, useRef } from "react";
import type { WorkspaceLayout } from "./api";
import { LAYOUT_CHOICES } from "./tiling";
import { layoutTitle } from "./zones/settings";

type Props = {
  label: string;
  disabled?: boolean;
  compact?: boolean;
  onZones?: () => void;
  configure?: Partial<Record<WorkspaceLayout, () => void>>;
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
  const passing = useRef(false);
  const openZones = () => {
    if (!passing.current) props.onZones?.();
  };
  const { inherited, value, disabled, label, compact, configure } = props;
  return (
    <fieldset className={`ws-choices ws-layout-options${compact ? " compact" : ""}`} role="radiogroup" aria-label={label} disabled={disabled}
      onKeyDown={(event) => { passing.current = event.key.startsWith("Arrow"); }}
      onKeyUp={() => { passing.current = false; }}
      onPointerDown={() => { passing.current = false; }}>
      {inherited && <label className="ws-choice ws-layout-inherit">
        <input type="radio" name={group} checked={value === null} onChange={() => props.onChange(null)} />
        <strong>{inherited.title} · {layoutTitle(inherited.layout)}</strong>
      </label>}
      {LAYOUT_CHOICES.map((choice) => {
        const tile = <label key={choice.value} className={`ws-choice ws-layout-tile${configure?.[choice.value] ? " configurable" : ""}`}>
        <span className={`ws-layout-preview ${choice.value}`} aria-hidden="true"><i /><i /><i /></span>
        <input type="radio" name={group} aria-label={choice.title} aria-describedby={compact ? undefined : `${group}-${choice.value}`}
          disabled={choice.value === "zones" && !props.onZones} checked={value === choice.value}
          onChange={() => choice.value === "zones" ? openZones() : props.onChange(choice.value)}
          onClick={choice.value === "zones" && value === "zones" ? openZones : undefined}
          onKeyDown={choice.value === "zones" ? (event) => {
            if (event.key !== "Enter") return;
            event.preventDefault();
            props.onZones?.();
          } : undefined} />
        <strong>{choice.title}</strong>{!compact && <small id={`${group}-${choice.value}`}>{choice.text}</small>}
      </label>;
        const open = configure?.[choice.value];
        return open ? <div key={choice.value} className="ws-layout-cell">
          {tile}
          <button type="button" className="btn sm ws-layout-configure" aria-label={`Configure ${choice.title}`} onClick={open}>Configure…</button>
        </div> : tile;
      })}
    </fieldset>
  );
}
