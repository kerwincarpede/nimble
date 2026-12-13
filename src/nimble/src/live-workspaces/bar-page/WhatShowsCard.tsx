import { Fragment, useId, useState } from "react";
import Dialog from "../../app/Dialog";
import { Switch } from "../../app/controls";
import { Icon } from "../../app/icons";
import { AiUsageChoices } from "../../bar/AiUsageAccounts";
import type { BarDisplayStatus, CapsuleId } from "../../bar/api";
import { Card } from "../PageParts";
import { CAPSULE_ICON, CAPSULE_NAME, capsuleGroups } from "./words";

export default function WhatShowsCard({ display, capsules, presetName, onChange, onReset }: {
  display: BarDisplayStatus;
  capsules: CapsuleId[];
  presetName: string;
  onChange: (id: CapsuleId, enabled: boolean) => void;
  onReset: () => void;
}) {
  const id = useId();
  const [configuring, setConfiguring] = useState(false);
  const rows = display.whatShows.filter((row) => capsules.includes(row.id));
  const groups = capsuleGroups(rows, { preset: display.using.preset, side: display.using.side, notched: display.notched });
  return (
    <Card id="ws-bar-shows" title="What shows" className="bp-shows"
      tools={display.whatShowsDiffers && <button type="button" className="btn sm ghost" onClick={onReset}>Use {presetName}’s capsules</button>}>
      <ul className="bp-caps" aria-label={`What shows on ${display.name}`}>
        {groups.map((group, index) => <Fragment key={group.label}>
          <li className="bp-group" id={`${id}-${index}`} aria-hidden="true">{group.label}</li>
          {group.rows.map((row) => {
            const name = CAPSULE_NAME[row.id];
            return (
              <li key={row.id} className={`bp-cap${row.enabled ? "" : " off"}`}>
                <span className="bp-cic" aria-hidden="true"><Icon name={CAPSULE_ICON[row.id]} /></span>
                <span className="bp-nm"><span>{name}</span>{row.id === "ai" && <small>Uses the network</small>}</span>
                <span className="bp-acts">
                  {row.id === "ai" && <button type="button" className="btn sm" aria-label="Configure AI usage" onClick={() => setConfiguring(true)}>Configure…</button>}
                  <Switch label={`Show ${name} on ${display.name}`} checked={row.enabled} describedBy={`${id}-${index}`}
                    onChange={(enabled) => onChange(row.id, enabled)} />
                </span>
              </li>
            );
          })}
        </Fragment>)}
      </ul>
      <p className="bp-foot">In the order they appear on the bar.</p>
      {configuring && <Dialog eyebrow="Workspace bar" title="AI usage" className="ws-dialogue bp-ai-dialog" onClose={() => setConfiguring(false)}
        footer={<button type="button" className="btn ink" onClick={() => setConfiguring(false)}>Done</button>}>
        <div className="dlg-body"><AiUsageChoices /></div>
      </Dialog>}
    </Card>
  );
}
