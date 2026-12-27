import type { ReactNode } from "react";
import { Segmented } from "../app/controls";
import { Icon } from "../app/icons";
import { keyName } from "../app/keys";
import { AppTile } from "../runtime/TargetFields";
import type { Platform } from "../runtime/types";
import { KIND_ICONS, kindOf, labelOf } from "./keymap";
import { keyCap, keySpoken } from "./menuKeys";
import { idOf, itemOn, laneAt, leadCap, sameCut, spokenCut, type Cut, type Lane, type Thing } from "./shortcutList";
import type { MenuItem } from "./types";

export interface Recording {
  thing: Thing;
  from: Cut | null;
  path: string[];
  clash: string | null;
  note: string | null;
}

const BOARD = [
  ["Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9", "Digit0"],
  ["KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyY", "KeyU", "KeyI", "KeyO", "KeyP"],
  ["KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK", "KeyL", "Semicolon"],
  ["KeyZ", "KeyX", "KeyC", "KeyV", "KeyB", "KeyN", "KeyM", "Comma", "Period", "Slash"],
];

function boardKey(code: string, platform: Platform): string {
  const name = keyName(code, platform).toLowerCase();
  return /^[\p{Script=Latin}\p{P}\p{S}\d]$/u.test(name) ? name : code.slice(-1).toLowerCase();
}

export function ItemIcon({ item, name, platform, size }: { item: MenuItem; name: string; platform: Platform; size: number }) {
  const target = item.type === "action" ? item.action.targets[platform] : null;
  if (target?.type === "app") return <AppTile name={name} app={target.app} size={size} />;
  const kind = kindOf(item, platform);
  return <span className={`sc-kind ty-${kind}`} style={{ width: size, height: size }}><Icon name={KIND_ICONS[kind]} /></span>;
}

export function Caps({ lane, path, platform, children }: { lane: Lane; path: string[]; platform: Platform; children?: ReactNode }) {
  return (
    <span className="sc-caps">
      <kbd className="kc sm sc-lead">{leadCap(lane, platform)}</kbd>
      {path.map((key, index) => <kbd key={`${key}-${index}`} className="kc sm signal">{keyCap(key, platform)}</kbd>)}
      {children}
    </span>
  );
}

export default function ShortcutRecorder({ rec, lane, lanes, best, spare, platform, onLane, onPress, onReplace, onMove, onChange, onRemove }: {
  rec: Recording;
  lane: Lane;
  lanes: Lane[];
  best: string | null;
  spare: string | null;
  platform: Platform;
  onLane: (id: string) => void;
  onPress: (key: string) => void;
  onReplace: () => void;
  onMove: () => void;
  onChange: (cut: Cut) => void;
  onRemove: (cut: Cut) => void;
}) {
  const { thing, from, path, clash, note } = rec;
  const other = clash ? itemOn(lane, path, clash) : undefined;
  const lead = leadCap(lane, platform);
  const inside = path.length ? itemOn(lane, path.slice(0, -1), path[path.length - 1]) : undefined;
  const written = (cut: Cut) => {
    const own = laneAt(lanes, cut.leaderId)!;
    return { own, spoken: spokenCut(own, cut.path, platform) };
  };

  let ask: ReactNode;
  let hint: string;
  if (clash && other) {
    ask = <><kbd className="kc sm signal">{keyCap(clash, platform)}</kbd> opens <b>{labelOf(other)}</b> now.</>;
    hint = "Or press another key.";
  } else if (inside?.type === "submenu") {
    ask = <>Press a key for <b>{thing.name}</b> in <b>{inside.label}</b>.</>;
    hint = "Backspace goes back out of the menu.";
  } else {
    ask = from ? <>Press a new shortcut for <b>{thing.name}</b>, in place of <Caps lane={written(from).own} path={from.path} platform={platform} />.</>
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
          <button type="button" className="btn" onClick={onReplace}>Replace</button>
          {spare && <button type="button" className="btn ink" onClick={onMove}>Move {labelOf(other)} to {keyCap(spare, platform)} <kbd className="kc xs">↵</kbd></button>}
        </div> : lanes.length > 1 && <Segmented label="Leader" size="sm" id="sc-lane" value={lane.id} onChange={onLane}
          options={lanes.map((each) => ({ value: each.id, label: <>{leadCap(each, platform)}{lanes.filter((twin) => !twin.hyper).length > 1 && !each.hyper && each.trigger.key ? <small>{each.name}</small> : null}</> }))} />}
      </div>
      {thing.cuts.length > 0 && <ul className="sc-tags" aria-label={`Shortcuts for ${thing.name}`}>
        {thing.cuts.map((cut) => {
          const { own, spoken } = written(cut);
          const on = sameCut(cut, from);
          return (
            <li key={`${cut.leaderId} ${cut.path.join(" ")}`} className={on ? "on" : undefined}>
              <button type="button" aria-pressed={on} aria-label={`Change ${spoken}`} title="Change this shortcut" onClick={() => onChange(cut)}><Caps lane={own} path={cut.path} platform={platform} /></button>
              <button type="button" className="icon-btn" aria-label={`Remove ${spoken}`} title="Remove this shortcut" onClick={() => onRemove(cut)}><Icon name="x" /></button>
            </li>
          );
        })}
      </ul>}
      <div className="sc-board" role="group" aria-label="Keys">
        {BOARD.map((row) => (
          <div key={row[0]}>
            {row.map((code) => {
              const key = boardKey(code, platform);
              const item = itemOn(lane, path, key);
              const label = item ? (item.type === "submenu" ? `${item.label} menu` : labelOf(item)) : key === best ? "suggested" : "free";
              const state = [item ? "taken" : "", item && idOf(item, platform) === thing.id ? "own" : "", !clash && key === best ? "best" : "", key === clash ? "hit" : ""].filter(Boolean).join(" ");
              return (
                <button key={code} type="button" tabIndex={-1} className={state || undefined} aria-label={`${keySpoken(key, platform)}, ${label}`} title={item ? label : undefined} onClick={() => onPress(key)}>
                  {keyCap(key, platform)}
                  {item && <ItemIcon item={item} name={labelOf(item)} platform={platform} size={20} />}
                </button>
              );
            })}
          </div>
        ))}
      </div>
    </section>
  );
}
