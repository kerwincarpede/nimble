import { useId, useState } from "react";
import Dialog from "../app/Dialog";
import { Icon } from "../app/icons";
import { modifierLabel } from "../app/keys";
import type { WorkspaceModifier } from "../live-workspaces/tiling";
import type { WorkspaceLayerEditor } from "./useWorkspaceLayerEditor";
import { changeWorkspaceModifier, restoreWorkspaceDefaults, withWorkspaceLayer } from "./workspaceLayerModel";
import { workspaceLayer } from "../live-workspaces/keyBindings";

const MODIFIERS: { value: WorkspaceModifier; name: string }[] = [
  { value: "Alt", name: "Option (⌥)" },
  { value: "Control", name: "Control (⌃)" },
  { value: "Super", name: "Command (⌘)" },
];

export default function WorkspaceKeyDialog({ editor, onApplied, onClose }: { editor: WorkspaceLayerEditor; onApplied: () => void; onClose: () => void }) {
  const ids = useId();
  const { settings, layer, leaderKeys, snapshot } = editor;
  const [choice, setChoice] = useState<WorkspaceModifier | "disabled">(layer.enabled ? layer.modifier : "disabled");
  const [restoring, setRestoring] = useState(false);
  const enabled = choice !== "disabled";
  const modifier = enabled ? choice : layer.modifier;
  const moved = modifier === layer.modifier ? { settings } : changeWorkspaceModifier(settings, modifier, leaderKeys);
  const problem = editor.problem ?? ("problem" in moved ? moved.problem : null);
  const cap = modifierLabel(modifier, "macos");

  const apply = () => {
    if ("problem" in moved) return;
    if (enabled !== layer.enabled || modifier !== layer.modifier) {
      editor.reset();
      editor.change(withWorkspaceLayer(moved.settings, { ...workspaceLayer(moved.settings), enabled }));
      onApplied();
    }
    onClose();
  };

  if (restoring) {
    const result = restoreWorkspaceDefaults(settings, snapshot?.workspaces.map(({ name }) => name) ?? [], leaderKeys);
    return (
      <Dialog key="restore" title="Restore Workspace defaults?" onClose={() => setRestoring(false)} footer={
        <>
          <button type="button" className="btn ghost" onClick={() => setRestoring(false)}>Cancel</button>
          {"settings" in result && <button type="button" className="btn ink" onClick={() => {
            editor.goTo([]);
            editor.change(result.settings);
            onApplied();
            onClose();
          }}>Restore defaults</button>}
        </>
      }>
        <div className="dlg-body">
          <p>This sets the Workspace key to Option and restores the suggested Workspace keys. Your other keys stay.</p>
          {"problem" in result ? <p role="alert">{result.problem}</p> : !!result.skipped?.length && <>
            <p>These keys are already taken and won’t change:</p>
            <ul>{result.skipped.map((reason) => <li key={reason}>{reason}</li>)}</ul>
          </>}
        </div>
      </Dialog>
    );
  }

  return (
    <Dialog key="edit" title="Edit Workspace key" eyebrow="Leader Cuts" className="ldr-dlg" onClose={onClose} footer={
      <>
        <button type="button" className="btn ghost" onClick={onClose}>Cancel</button>
        <button type="button" className="btn ink" disabled={!!problem} onClick={apply}>Done</button>
      </>
    }>
      <div className="dlg-body ldr-dlg-body">
        <div className="hyper-list">
          <div className="hyper-row">
            <div className="hyper-row-head">
              <label htmlFor={`${ids}-key`} className="hyper-title">Workspace key</label>
              <select id={`${ids}-key`} className="hyper-select" data-autofocus value={choice} onChange={(event) => setChoice(event.target.value as typeof choice)}>
                <option value="disabled">Disabled</option>
                {MODIFIERS.map(({ value, name }) => <option key={value} value={value}>{name}</option>)}
              </select>
            </div>
            <p className="hyper-help">
              {enabled
                ? `Hold ${cap} and press a key to switch Workspaces or run an action. Hold ${cap}⇧ for a second set of keys.`
                : "Your Workspace keys and added actions stop working. Nimble keeps them for when you choose a key again."}
            </p>
          </div>
          <div className="hyper-row">
            <div className="hyper-row-head">
              <span className="hyper-title">Suggested keys</span>
              <button type="button" className="btn sm" disabled={!!editor.problem} onClick={() => setRestoring(true)}>Restore Workspace defaults…</button>
            </div>
            <p className="hyper-help">Goes back to Option, with a number for each Workspace.</p>
          </div>
        </div>
        <div className="chip-note"><Icon name="info" /><span>Window keys, such as Focus left, and command keys from tiling.toml keep their own shortcuts and keep working.</span></div>
        {problem && <div className="chip-note warn" role="alert"><Icon name="warn" /><span>{problem}</span></div>}
      </div>
    </Dialog>
  );
}
