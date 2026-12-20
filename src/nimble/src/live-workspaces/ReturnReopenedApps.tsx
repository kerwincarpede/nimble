import { useId } from "react";
import { Switch } from "../app/controls";

const LABEL = "Return reopened apps to their Workspace";

export default function ReturnReopenedApps({ on, disabled, onSwitch }: {
  on: boolean;
  disabled: boolean;
  onSwitch: (on: boolean) => void;
}) {
  const hint = useId();
  return (
    <section className="ws-card wp-card ar-builtin" aria-label={LABEL}>
      <div className="ar-builtin-line">
        <span className="ar-name">
          <strong>{LABEL}</strong>
          <small id={hint}>An app you open again opens its window on the Workspace its last window closed on. Benches and rules come first.</small>
        </span>
        <Switch label={LABEL} describedBy={hint} checked={on} disabled={disabled} onChange={onSwitch} />
      </div>
    </section>
  );
}
