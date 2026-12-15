import { useState } from "react";
import Dialog from "../../app/Dialog";
import { AiUsageChoices } from "../../bar/AiUsageAccounts";
import type { CapsuleId } from "../../bar/api";
import { Card } from "../PageParts";
import { columnsOf, type Placed, type ZonedDisplay } from "./arrangement";
import CapsuleBoard from "./CapsuleBoard";
import { CAPSULE_NAME } from "./words";

export default function WhatShowsCard({ display, capsules, presetName, onChange, onArrange, onReset }: {
  display: ZonedDisplay;
  capsules: CapsuleId[];
  presetName: string;
  onChange: (id: CapsuleId, enabled: boolean) => void;
  onArrange: (list: Placed[]) => void;
  onReset: () => void;
}) {
  const [choosing, setChoosing] = useState(false);
  const [configuring, setConfiguring] = useState(false);
  const [beforeReset, setBeforeReset] = useState<{ preset: string; list: Placed[] } | null>(null);
  const undoable = !display.whatShowsDiffers && beforeReset?.preset === display.using.preset ? beforeReset.list : null;
  const reset = () => {
    setBeforeReset({ preset: display.using.preset, list: display.whatShows });
    onReset();
  };
  return (
    <>
      <Card id="ws-bar-shows" title="What shows" className="bp-shows"
        tools={<button type="button" className="btn sm" aria-haspopup="dialog" onClick={() => setChoosing(true)}>Choose capsules…</button>}>
        <dl className="bp-shown">
          {columnsOf(display, display.whatShows, capsules).map((column) => <div key={column.zone}>
            <dt className="bp-zone-h">{column.label}</dt>
            <dd>{column.rows.filter((row) => row.enabled).map((row) => CAPSULE_NAME[row.id]).join(", ") || <span className="ws-muted">Nothing</span>}</dd>
          </div>)}
        </dl>
      </Card>
      {choosing && <Dialog eyebrow={display.name} title="What shows" className="ws-dialogue bp-shows-dialog" onClose={() => setChoosing(false)}
        footer={<>
          {(display.whatShowsDiffers || undoable) && <button type="button" className="btn ghost bp-reset"
            onClick={undoable ? () => onArrange(undoable) : reset}>{undoable ? "Undo" : `Use ${presetName}’s capsules`}</button>}
          <button type="button" className="btn ink" onClick={() => setChoosing(false)}>Done</button>
        </>}>
        <div className="dlg-body">
          <CapsuleBoard display={display} capsules={capsules} onConfigure={() => setConfiguring(true)}
            onChange={(id, enabled) => { setBeforeReset(null); onChange(id, enabled); }}
            onArrange={(list) => { setBeforeReset(null); onArrange(list); }} />
          <p className="visually-hidden" role="status">{undoable ? `${display.name} shows ${presetName}’s capsules again.` : ""}</p>
        </div>
      </Dialog>}
      {configuring && <Dialog eyebrow="Workspace bar" title="AI usage" className="ws-dialogue bp-ai-dialog" onClose={() => setConfiguring(false)}
        footer={<button type="button" className="btn ink" onClick={() => setConfiguring(false)}>Done</button>}>
        <div className="dlg-body"><AiUsageChoices /></div>
      </Dialog>}
    </>
  );
}
