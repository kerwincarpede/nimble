import { useId, useState } from "react";
import Dialog from "../app/Dialog";
import Dropdown from "../app/Dropdown";
import { Icon } from "../app/icons";
import { modifierLabel } from "../app/keys";
import { useHost } from "../app/platform";
import type { WorkspaceModifier } from "../live-workspaces/tiling";
import type { Platform } from "../runtime/types";
import type { WorkspaceLayerEditor } from "./useWorkspaceLayerEditor";
import { changeWorkspaceModifier, withWorkspaceLayer, WORKSPACE_MODIFIERS } from "./workspaceLayerModel";
import { workspaceLayer } from "../live-workspaces/keyBindings";
import ResetKeys from "../live-workspaces/ResetKeysDialog";
import { useStyleContext } from "../live-workspaces/useStyleContext";

function modifierName(value: WorkspaceModifier, platform: Platform): string {
  return platform === "macos" ? WORKSPACE_MODIFIERS.find((entry) => entry.value === value)?.name ?? value : modifierLabel(value, platform);
}

export default function WorkspaceKeyDialog({ editor, onApplied, onClose }: { editor: WorkspaceLayerEditor; onApplied: () => void; onClose: () => void }) {
  const ids = useId();
  const { platform } = useHost();
  const { settings, layer, leaderKeys, snapshot } = editor;
  const context = useStyleContext(snapshot);
  const [choice, setChoice] = useState<WorkspaceModifier | "disabled">(layer.enabled ? layer.modifier : "disabled");
  const [resetting, setResetting] = useState(false);
  const [backToReset, setBackToReset] = useState(false);
  const cancelReset = () => {
    setResetting(false);
    setBackToReset(true);
  };
  const enabled = choice !== "disabled";
  const modifier = enabled ? choice : layer.modifier;
  const moved = modifier === layer.modifier ? { settings } : changeWorkspaceModifier(settings, modifier, leaderKeys, platform);
  const problem = editor.problem ?? ("problem" in moved ? moved.problem : null);
  const cap = modifierLabel(modifier, platform);

  const apply = () => {
    if ("problem" in moved) return;
    if (enabled !== layer.enabled || modifier !== layer.modifier) {
      editor.reset();
      editor.change(withWorkspaceLayer(moved.settings, { ...workspaceLayer(moved.settings), enabled }));
      onApplied();
    }
    onClose();
  };

  if (resetting) {
    return <ResetKeys settings={settings} context={context} onClose={cancelReset} onReset={() => {
      editor.goTo([]);
      editor.resetKeys(context);
      onApplied();
      onClose();
    }} />;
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
              <Dropdown id={`${ids}-key`} className="hyper-select" autoFocus={!backToReset} value={choice} options={[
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
              <span className="hyper-title">Default keys</span>
              <button type="button" className="btn sm" data-autofocus={backToReset || undefined} disabled={!!editor.problem} onClick={() => setResetting(true)}>Reset keys…</button>
            </div>
            <p className="hyper-help">Puts window, Workspace, display, bar panel and service mode keys back to the defaults for your key style.</p>
          </div>
        </div>
        <div className="chip-note"><Icon name="info" /><span>Changing the Workspace key leaves your window keys, such as Focus left, and command keys as they are.</span></div>
        {problem && <div className="chip-note warn" role="alert"><Icon name="warn" /><span>{problem}</span></div>}
      </div>
    </Dialog>
  );
}
