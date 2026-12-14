import { Fragment, useId, useLayoutEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import Dialog from "../../app/Dialog";
import { Switch } from "../../app/controls";
import { Grip, Icon } from "../../app/icons";
import { useFlip } from "../../app/motion";
import { AiUsageChoices } from "../../bar/AiUsageAccounts";
import type { BarDisplayStatus, CapsuleId } from "../../bar/api";
import { dropIndex } from "../../workspace/rowPositions";
import { Card } from "../PageParts";
import { blocksOf, movedText, stepped, withBlockOrder } from "./capsuleOrder";
import { CAPSULE_ICON, CAPSULE_NAME, capsuleGroups } from "./words";

const FOOT = "In the order they appear. Drag a handle to move one within its place, or focus it and press the Up or Down arrow key.";
const name = (id: CapsuleId) => CAPSULE_NAME[id];

interface Drag {
  id: CapsuleId;
  pointer: number;
  start: CapsuleId[];
  block: CapsuleId[];
}

/** Each row of `block` where it sits in the list without the FLIP transforms, so a drop lands where the rows will settle. */
function settled(list: HTMLElement, block: CapsuleId[]) {
  const top = list.getBoundingClientRect().top + list.clientTop;
  return block.flatMap((id) => {
    const row = list.querySelector<HTMLElement>(`:scope > [data-k="${id}"]`);
    return row ? [{ top: top + row.offsetTop, height: row.offsetHeight }] : [];
  });
}

export default function WhatShowsCard({ display, capsules, presetName, onChange, onReorder, onReset }: {
  display: BarDisplayStatus;
  capsules: CapsuleId[];
  presetName: string;
  onChange: (id: CapsuleId, enabled: boolean) => void;
  onReorder: (order: CapsuleId[]) => void;
  onReset: () => void;
}) {
  const id = useId();
  const list = useRef<HTMLUListElement>(null);
  const grips = useRef(new Map<CapsuleId, HTMLButtonElement>());
  const refocus = useRef<CapsuleId | null>(null);
  const [configuring, setConfiguring] = useState(false);
  const [drag, showDrag] = useState<Drag | null>(null);
  const active = useRef<Drag | null>(null);
  const setDrag = (next: Drag | null) => {
    active.current = next;
    showDrag(next);
  };
  const [announce, setAnnounce] = useState("");
  const rows = display.whatShows.filter((row) => capsules.includes(row.id));
  const all = display.whatShows.map((row) => row.id);
  const shownIds = drag ? withBlockOrder(rows.map((row) => row.id), drag.block) : rows.map((row) => row.id);
  const shown = shownIds.map((capsule) => rows.find((row) => row.id === capsule)!);
  const groups = capsuleGroups(shown, { preset: display.using.preset, side: display.using.side, notched: display.notched });
  const order = shownIds.join();
  useFlip(list, order);
  useLayoutEffect(() => {
    const wanted = refocus.current && grips.current.get(refocus.current);
    refocus.current = null;
    if (wanted && document.activeElement !== wanted) wanted.focus({ preventScroll: true });
  }, [order]);

  const blockOf = (capsule: CapsuleId) => groups.flatMap((group) => blocksOf(group.rows)).find((block) => block.includes(capsule)) ?? [capsule];
  const groupOf = (capsule: CapsuleId) => groups.find((group) => group.rows.some((row) => row.id === capsule))?.label ?? "";
  const commit = (capsule: CapsuleId, block: CapsuleId[]) => {
    onReorder(withBlockOrder(all, block));
    setAnnounce(movedText(block, capsule, name));
  };

  const keyMove = (event: KeyboardEvent<HTMLButtonElement>, capsule: CapsuleId) => {
    if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
    event.preventDefault();
    const step = event.key === "ArrowUp" ? -1 : 1;
    const next = stepped(blockOf(capsule), capsule, step);
    if (!next) {
      setAnnounce(`${name(capsule)} is already ${step < 0 ? "first" : "last"} in ${groupOf(capsule)}.`);
      return;
    }
    refocus.current = capsule;
    commit(capsule, next);
  };

  const startDrag = (event: PointerEvent<HTMLButtonElement>, capsule: CapsuleId) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.currentTarget.focus({ preventScroll: true });
    event.currentTarget.setPointerCapture?.(event.pointerId);
    const block = blockOf(capsule);
    setDrag({ id: capsule, pointer: event.pointerId, start: block, block });
  };
  const moveDrag = (event: PointerEvent<HTMLButtonElement>) => {
    const drag = active.current;
    if (!drag || event.pointerId !== drag.pointer || !list.current) return;
    const from = drag.block.indexOf(drag.id);
    const to = dropIndex(settled(list.current, drag.block), from, event.clientY);
    if (to === from) return;
    const block = [...drag.block];
    block.splice(to, 0, ...block.splice(from, 1));
    setDrag({ ...drag, block });
  };
  const endDrag = (event: PointerEvent<HTMLButtonElement>, drop: boolean) => {
    const drag = active.current;
    if (!drag || event.pointerId !== drag.pointer) return;
    setDrag(null);
    if (!drop || drag.block.join() === drag.start.join()) return;
    refocus.current = drag.id;
    commit(drag.id, drag.block);
  };
  const cancelDrag = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (event.key !== "Escape" || !active.current) return;
    event.preventDefault();
    event.stopPropagation();
    setDrag(null);
  };

  return (
    <Card id="ws-bar-shows" title="What shows" className="bp-shows"
      tools={display.whatShowsDiffers && <button type="button" className="btn sm ghost" onClick={onReset}>Use {presetName}’s capsules</button>}>
      <ul ref={list} className={`bp-caps${drag ? " sorting" : ""}`} aria-label={`What shows on ${display.name}`}>
        {groups.map((group, index) => <Fragment key={group.label}>
          <li className="bp-group" id={`${id}-${index}`} aria-hidden="true">{group.label}</li>
          {group.rows.map((row) => {
            const label = name(row.id);
            const movable = blockOf(row.id).length > 1;
            return (
              <li key={row.id} data-k={row.id} className={["bp-cap", row.enabled ? "" : "off", drag?.id === row.id ? "dragging" : ""].filter(Boolean).join(" ")}>
                {movable
                  ? <button type="button" className="bp-grip" aria-label={`Move ${label}`} aria-describedby={`${id}-foot`} title={`Move ${label}`}
                    ref={(element) => { if (element) grips.current.set(row.id, element); else grips.current.delete(row.id); }}
                    onKeyDown={(event) => { cancelDrag(event); keyMove(event, row.id); }}
                    onPointerDown={(event) => startDrag(event, row.id)} onPointerMove={moveDrag}
                    onPointerUp={(event) => endDrag(event, true)} onPointerCancel={(event) => endDrag(event, false)}
                    onLostPointerCapture={(event) => endDrag(event, true)}><Grip /></button>
                  : <span className="bp-grip still" aria-hidden="true"><Grip /></span>}
                <span className="bp-cic" aria-hidden="true"><Icon name={CAPSULE_ICON[row.id]} /></span>
                <span className="bp-nm"><span>{label}</span>{row.id === "ai" && <small>Uses the network</small>}</span>
                <span className="bp-acts">
                  {row.id === "ai" && <button type="button" className="btn sm" aria-label="Configure AI usage" onClick={() => setConfiguring(true)}>Configure…</button>}
                  <Switch label={`Show ${label} on ${display.name}`} checked={row.enabled} describedBy={`${id}-${index}`}
                    onChange={(enabled) => onChange(row.id, enabled)} />
                </span>
              </li>
            );
          })}
        </Fragment>)}
      </ul>
      <p className="bp-foot" id={`${id}-foot`}>{FOOT}</p>
      <p className="visually-hidden" role="status">{announce}</p>
      {configuring && <Dialog eyebrow="Workspace bar" title="AI usage" className="ws-dialogue bp-ai-dialog" onClose={() => setConfiguring(false)}
        footer={<button type="button" className="btn ink" onClick={() => setConfiguring(false)}>Done</button>}>
        <div className="dlg-body"><AiUsageChoices /></div>
      </Dialog>}
    </Card>
  );
}
