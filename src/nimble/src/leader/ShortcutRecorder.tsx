import type { ReactNode } from "react";
import { Segmented } from "../app/controls";
import { Icon } from "../app/icons";
import { AppTile } from "../runtime/TargetFields";
import type { Platform } from "../runtime/types";
import { KIND_ICONS, kindOf, labelOf } from "./keymap";
import { keyCap } from "./menuKeys";
import { itemOn, laneAt, leadCap, type Cut, type Lane, type Thing } from "./shortcutList";
import type { MenuItem } from "./types";

export interface Recording {
  thing: Thing;
  from: Cut | null;
  path: string[];
  clash: string | null;
  note: string | null;
}

export function ItemIcon({ item, name, platform, size }: { item: MenuItem; name: string; platform: Platform; size: number }) {
  const target = item.type === "action" ? item.action.targets[platform] : null;
  if (target?.type === "app") return <AppTile name={name} app={target.app} size={size} />;
  const kind = kindOf(item, platform);
  return <span className={`sc-kind ty-${kind}`} style={{ width: size, height: size }}><Icon name={KIND_ICONS[kind]} /></span>;
}

export function Caps({ lane, path, platform, lost, children }: { lane: Lane; path: string[]; platform: Platform; lost?: boolean; children?: ReactNode }) {
  return (
    <span className="sc-caps">
      <kbd className="kc sm sc-lead">{leadCap(lane, platform)}</kbd>
      {path.map((key, index) => <kbd key={`${key}-${index}`} className={`kc sm signal${lost ? " lost" : ""}`}>{keyCap(key, platform)}</kbd>)}
      {children}
    </span>
  );
}

export default function ShortcutRecorder({ rec, lane, lanes, spare, platform, onLane, onReplace, onMove }: {
  rec: Recording;
  lane: Lane;
  lanes: Lane[];
  spare: string | null;
  platform: Platform;
  onLane: (id: string) => void;
  onReplace: () => void;
  onMove: () => void;
}) {
  const { thing, from, path, clash, note } = rec;
  const other = clash ? itemOn(lane, path, clash) : undefined;
  const lead = leadCap(lane, platform);
  const inside = path.length ? itemOn(lane, path.slice(0, -1), path[path.length - 1]) : undefined;
  let ask: ReactNode;
  let hint: string;
  if (clash && other) {
    ask = <><kbd className="kc sm signal">{keyCap(clash, platform)}</kbd> opens <b>{labelOf(other)}</b> now.</>;
    hint = "Or press another key.";
  } else if (inside?.type === "submenu") {
    ask = <>Press a key for <b>{thing.name}</b> in <b>{inside.label}</b>.</>;
    hint = "⌫ goes back out of the menu.";
  } else {
    ask = from ? <>Press a new shortcut for <b>{thing.name}</b>, in place of <Caps lane={laneAt(lanes, from.leaderId)!} path={from.path} platform={platform} />.</>
      : <>Press {thing.cuts.length ? "another" : "a"} shortcut for <b>{thing.name}</b>.</>;
    hint = lane.hyper ? "Hold Hyper and press a key, or just press the key." : `Press ${lead} then a key, or just the key.`;
  }

  return (
    <section className="sc-sheet" aria-label={`Shortcut for ${thing.name}`}>
      <div className="sc-ask">
        <div role="status">
          <p>{ask}</p>
          <small className={note ? "sc-note" : undefined}>{note ?? hint}</small>
        </div>
        {clash && other ? <div className="sc-choices">
          <button type="button" className="btn" tabIndex={0} onClick={onReplace}>Replace {labelOf(other)}{!spare && <> <kbd className="kc xs">↵</kbd></>}</button>
          {spare && <button type="button" className="btn ink" tabIndex={0} onClick={onMove}>Move {labelOf(other)} to <kbd className="kc xs">{keyCap(spare, platform)}</kbd> <kbd className="kc xs">↵</kbd></button>}
        </div> : lanes.length > 1 && <Segmented label="Leader" size="sm" id="sc-lane" value={lane.id} onChange={onLane}
          options={lanes.map((each) => ({ value: each.id, label: <>{leadCap(each, platform)}{lanes.filter((twin) => !twin.hyper).length > 1 && !each.hyper && each.trigger.key ? <small>{each.name}</small> : null}</> }))} />}
      </div>
    </section>
  );
}
