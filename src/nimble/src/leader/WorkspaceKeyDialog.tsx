import { useId, useState } from "react";
import Dialog from "../app/Dialog";
import Dropdown from "../app/Dropdown";
import { Icon } from "../app/icons";
import { modifierLabel } from "../app/keys";
import { useHost } from "../app/platform";
import type { WorkspaceModifier } from "../live-workspaces/tiling";
import type { Platform } from "../runtime/types";
import type { WorkspaceLayerEditor } from "./useWorkspaceLayerEditor";
import { changeWorkspaceModifier, restoreWorkspaceDefaults, withWorkspaceLayer, WORKSPACE_MODIFIERS } from "./workspaceLayerModel";
import { workspaceLayer } from "../live-workspaces/keyBindings";

function modifierName(value: WorkspaceModifier, platform: Platform): string {
  return platform === "macos" ? WORKSPACE_MODIFIERS.find((entry) => entry.value === value)?.name ?? value : modifierLabel(value, platform);
}

export default function WorkspaceKeyDialog({ editor, onApplied, onClose }: { editor: WorkspaceLayerEditor; onApplied: () => void; onClose: () => void }) {
  const ids = useId();
  const { platform } = useHost();
  const { settings, layer, leaderKeys, snapshot } = editor;
  const [choice, setChoice] = useState<WorkspaceModifier | "disabled">(layer.enabled ? layer.modifier : "disabled");
  const [restoring, setRestoring] = useState(false);
  const [backToRestore, setBackToRestore] = useState(false);
  const cancelRestore = () => {
    setRestoring(false);
    setBackToRestore(true);
  };
  const enabled = choice !== "disabled";
  const modifier = enabled ? choice : layer.modifier;
  const moved = modifier === layer.modifier ? { settings } : changeWorkspaceModifier(settings, modifier, leaderKeys, platform);
  const problem = editor.problem ?? ("problem" in moved ? moved.problem : null);
  const cap = modifierLabel(modifier, platform);
  const defaultName = platform === "macos" ? "Option" : modifierLabel("Alt", platform);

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
    const result = restoreWorkspaceDefaults(settings, snapshot?.workspaces.map(({ name }) => name) ?? [], leaderKeys, platform);
    return (
      <Dialog key="restore" title="Restore Workspace defaults?" onClose={cancelRestore} footer={
        <>
          <button type="button" className="btn ghost" onClick={cancelRestore}>Cancel</button>
          {"settings" in result && <button type="button" className="btn ink" onClick={() => {
            editor.goTo([]);
            editor.change(result.settings);
            onApplied();
            onClose();
          }}>Restore defaults</button>}
        </>
      }>
        <div className="dlg-body">
          <p>This sets the Workspace key to {defaultName} and restores the suggested Workspace keys. Your other keys stay.</p>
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
              <Dropdown id={`${ids}-key`} className="hyper-select" autoFocus={!backToRestore} value={choice} options={[
                { value: "disabled", label: "Disabled" },
                ...WORKSPACE_MODIFIERS.map(({ value }) => ({ value, label: modifierName(value, platform) })),
              ]} onChange={(value) => setChoice(WORKSPACE_MODIFIERS.find((entry) => entry.value === value)?.value ?? "disabled")} />
            </div>
            <p className="hyper-help">
              {enabled
                ? `Hold ${cap} and press a key to switch Workspaces or run an action. Hold ${modifierLabel(`${modifier}+Shift`, platform)} for a second set of keys.`
                : "Your Workspace keys and added actions stop working. Nimble keeps them for when you choose a key again."}
            </p>
          </div>
          <div className="hyper-row">
            <div className="hyper-row-head">
              <span className="hyper-title">Suggested keys</span>
              <button type="button" className="btn sm" data-autofocus={backToRestore || undefined} disabled={!!editor.problem} onClick={() => setRestoring(true)}>Restore Workspace defaults…</button>
            </div>
            <p className="hyper-help">Goes back to {defaultName}, with a number for each Workspace.</p>
          </div>
        </div>
        <div className="chip-note"><Icon name="info" /><span>Window keys, such as Focus left, and command keys from your configuration keep their own shortcuts and keep working.</span></div>
        {problem && <div className="chip-note warn" role="alert"><Icon name="warn" /><span>{problem}</span></div>}
      </div>
    </Dialog>
  );
}
