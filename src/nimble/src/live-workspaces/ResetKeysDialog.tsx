import Dialog from "../app/Dialog";
import { Icon } from "../app/icons";
import { Chord } from "./KeyCaps";
import KeyChanges from "./KeyChanges";
import { boundNow, compareKeys, styleSummary, type StyleContext } from "./keyStyles";
import { resetKeys } from "./resetKeys";
import { SkippedKeys } from "./StylePreview";
import type { TilingSettings } from "./tiling";
import "./keyStyles.css";

export default function ResetKeys({ settings, context, busy = false, error, onReset, onClose }: {
  settings: TilingSettings | null;
  context: StyleContext;
  busy?: boolean;
  error?: string | null;
  onReset: () => void;
  onClose: () => void;
}) {
  const { platform, layout } = context;
  const { current, choice, plan, moved } = resetKeys(settings, context);
  const changes = compareKeys(boundNow(settings, current, context), plan.bound);
  const chord = (value: string) => <Chord chord={value} platform={platform} layout={layout} modifier={choice.modifier} />;
  return (
    <Dialog title="Reset keys?" className="reset-keys" onClose={onClose} footer={<>
      {error && <p className="why bad" role="alert"><Icon name="warn" />{error}</p>}
      <button type="button" className="btn ghost" data-autofocus onClick={onClose}>Cancel</button>
      <button type="button" className="btn danger" disabled={busy} onClick={onReset}>Reset keys</button>
    </>}>
      <div className="dlg-body">
        <p>Your window, Workspace, display, bar panel and service mode keys go back to the defaults for <b>{styleSummary(choice, platform)}</b>. Commands to run and actions you added in Workspace shortcuts stay.</p>
        {moved.length > 0 && <>
          <p>These get a different key:</p>
          <ul className="moved-keys" aria-label="Keys that move">{moved.map(({ label, from, to }) => (
            <li key={`${from} ${label}`}><span>{label}</span><span>{chord(from)} → {to ? chord(to) : "No key is free"}</span></li>
          ))}</ul>
        </>}
        <section className="style-changes" aria-label="What changes">
          <h4>What changes</h4>
          <KeyChanges changes={changes} context={context} before={current?.modifier} after={choice.modifier} />
          <SkippedKeys plan={plan} context={context} modifier={choice.modifier} />
        </section>
      </div>
    </Dialog>
  );
}
