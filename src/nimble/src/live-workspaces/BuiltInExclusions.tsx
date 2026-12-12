import { useId } from "react";
import { Switch } from "../app/controls";
import type { BuiltInGroup } from "../workspace/api";

function Group({ group, disabled, onSwitch }: {
  group: BuiltInGroup;
  disabled: boolean;
  onSwitch: (id: string, on: boolean, label: string) => void;
}) {
  const hint = useId();
  return (
    <li className="ar-builtin-group">
      <div className="ar-builtin-line">
        <span className="ar-name"><strong>{group.label}</strong><small id={hint}>{group.hint}</small></span>
        <Switch label={group.label} describedBy={hint} checked={group.on} disabled={disabled}
          onChange={(on) => onSwitch(group.id, on, group.label)} />
      </div>
      {group.entries.length > 0 && (
        <ul aria-label={`${group.label} entries`}>
          {group.entries.map((entry) => (
            <li key={entry.id} className="ar-builtin-line">
              <span>{entry.label}</span>
              <Switch label={`${entry.label} in ${group.label}`} checked={group.on && entry.on} disabled={disabled || !group.on}
                onChange={(on) => onSwitch(entry.id, on, entry.label)} />
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

export default function BuiltInExclusions({ groups, disabled, onSwitch }: {
  groups: BuiltInGroup[];
  disabled: boolean;
  onSwitch: (id: string, on: boolean, label: string) => void;
}) {
  const title = useId();
  return (
    <section className="ws-card wp-card ar-builtin" aria-labelledby={title}>
      <header className="wp-card-h"><h2 id={title}>Excluded by default</h2></header>
      <p className="ws-muted">Nimble doesn’t tile, move or hide these windows. Switch one off to manage it like any other window. Your own rule for an app comes first.</p>
      <ul className="ar-builtin-groups" aria-label="Built-in exclusions">
        {groups.map((group) => <Group key={group.id} group={group} disabled={disabled} onSwitch={onSwitch} />)}
      </ul>
    </section>
  );
}
