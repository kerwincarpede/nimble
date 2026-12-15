import { useState } from "react";
import Dialog from "../../app/Dialog";
import { AiUsageChoices } from "../../bar/AiUsageAccounts";
import type { CapsuleId } from "../../bar/api";
import type { Placed, ZonedDisplay } from "./arrangement";
import CapsuleBoard from "./CapsuleBoard";
import { SidePart } from "./SidePart";

export default function WhatShowsCard({ display, capsules, presetName, onChange, onArrange, onReset }: {
  display: ZonedDisplay;
  capsules: CapsuleId[];
  presetName: string;
  onChange: (id: CapsuleId, enabled: boolean) => void;
  onArrange: (list: Placed[]) => void;
  onReset: () => void;
}) {
  const [configuring, setConfiguring] = useState(false);
  const [beforeReset, setBeforeReset] = useState<{ preset: string; list: Placed[] } | null>(null);
  const undoable = !display.whatShowsDiffers && beforeReset?.preset === display.using.preset ? beforeReset.list : null;
  const reset = () => {
    setBeforeReset({ preset: display.using.preset, list: display.whatShows });
    onReset();
  };
  return (
    <>
      <SidePart id="ws-bar-shows" title="What shows"
        tools={(display.whatShowsDiffers || undoable) && <button type="button" className="btn sm ghost bp-reset"
          onClick={undoable ? () => onArrange(undoable) : reset}>{undoable ? "Undo" : `Use ${presetName}’s capsules`}</button>}>
        <CapsuleBoard display={display} capsules={capsules} onConfigure={() => setConfiguring(true)}
          onChange={(id, enabled) => { setBeforeReset(null); onChange(id, enabled); }}
          onArrange={(list) => { setBeforeReset(null); onArrange(list); }} />
        <p className="bp-foot">Hover a capsule on the bar to see its details; click to keep them open.</p>
        <p className="visually-hidden" role="status">{undoable ? `${display.name} shows ${presetName}’s capsules again.` : ""}</p>
      </SidePart>
      {configuring && <Dialog eyebrow="Workspace bar" title="AI usage" className="ws-dialogue bp-ai-dialog" onClose={() => setConfiguring(false)}
        footer={<button type="button" className="btn ink" onClick={() => setConfiguring(false)}>Done</button>}>
        <div className="dlg-body"><AiUsageChoices /></div>
      </Dialog>}
    </>
  );
}
