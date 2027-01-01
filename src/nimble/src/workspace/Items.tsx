import { useEffect, useId, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { focusAfterClick } from "../app/focusAfterClick";
import { Grip, Icon, type IconName } from "../app/icons";
import { hereName, useHost } from "../app/platform";
import { AppPicker, AppTile, TargetFields } from "../runtime/TargetFields";
import { PLATFORM_NAMES, type Action } from "../runtime/types";
import { targetFor } from "./apps";
import type { Health } from "./health";
import { canRerunOnSwitch, TARGET_ICONS, targetSummary } from "./profile";
import { useItemOrder } from "./useItemOrder";

interface Props {
  items: Action[];
  health: (item: Action) => Health;
  onChange: (items: Action[], options?: { quiet?: boolean }) => void;
  onRemove: (item: Action) => void;
  rerunOnSwitch?: string[];
  onToggleRerun?: (itemId: string, enabled: boolean) => void;
  empty?: string;
}

export default function Items({ items, health, onChange, onRemove, rerunOnSwitch, onToggleRerun, empty }: Props) {
  const [open, setOpen] = useState<Set<string>>(new Set());
  const { list, shown, announce, dragging, move, startDrag, moveDrag, endDrag, cancelDrag } = useItemOrder<HTMLUListElement>(items, onChange);

  const replace = (next: Action, quiet = true) => onChange(items.map((item) => (item.id === next.id ? next : item)), { quiet });
  const remove = (item: Action) => {
    const index = items.findIndex(({ id }) => id === item.id);
    const next = items[index + 1] ?? items[index - 1];
    onRemove(item);
    if (!next) return;
    requestAnimationFrame(() => {
      const row = [...list.current?.querySelectorAll<HTMLElement>(":scope > li") ?? []].find((element) => element.dataset.k === next.id);
      row?.querySelector<HTMLButtonElement>(".rm")?.focus({ preventScroll: true });
    });
  };

  return (
    <>
      <ul className="items" ref={list} aria-label="Things to open">
        {!shown.length && <li className="insp-empty">{empty ?? "Nothing here yet. Choose Add to pick an app, folder, website or command."}</li>}
        {shown.map((item, index) => (
          <ItemRow
            key={item.id}
            item={item}
            health={health(item)}
            open={open.has(item.id)}
            dragging={dragging === item.id}
            rerun={rerunOnSwitch?.includes(item.id) ?? false}
            onToggle={() => setOpen((current) => {
              const next = new Set(current);
              if (!next.delete(item.id)) next.add(item.id);
              return next;
            })}
            onKey={(event) => {
              if (event.key === "ArrowUp" || event.key === "ArrowDown") {
                event.preventDefault();
                move(index, index + (event.key === "ArrowUp" ? -1 : 1));
              }
            }}
            onPointerDown={(event) => startDrag(event, item.id)}
            onPointerMove={moveDrag}
            onPointerUp={endDrag}
            onPointerCancel={cancelDrag}
            onChange={replace}
            onToggleRerun={onToggleRerun ? (enabled) => onToggleRerun(item.id, enabled) : undefined}
            onRemove={() => remove(item)}
          />
        ))}
      </ul>
      <p className="visually-hidden" role="status">{announce}</p>
    </>
  );
}

interface RowProps {
  item: Action;
  health: Health;
  open: boolean;
  dragging: boolean;
  rerun: boolean;
  onToggle: () => void;
  onKey: (event: KeyboardEvent) => void;
  onPointerDown: (event: PointerEvent<HTMLButtonElement>) => void;
  onPointerMove: (event: PointerEvent<HTMLButtonElement>) => void;
  onPointerUp: () => void;
  onPointerCancel: () => void;
  onChange: (item: Action, quiet?: boolean) => void;
  onToggleRerun?: (enabled: boolean) => void;
  onRemove: () => void;
}

function ItemRow({ item, health, open, dragging, rerun, onToggle, onKey, onPointerDown, onPointerMove, onPointerUp, onPointerCancel, onChange, onToggleRerun, onRemove }: RowProps) {
  const { platform } = useHost();
  const ids = useId();
  const [choosing, setChoosing] = useState(false);
  const chooser = useRef<HTMLButtonElement>(null);
  const edit = useRef<HTMLButtonElement>(null);
  const chose = useRef(false);
  useEffect(() => {
    if (!choosing && chose.current) (chooser.current ?? edit.current)?.focus();
    chose.current = choosing;
  }, [choosing]);
  const target = item.targets[platform];
  const canRerun = canRerunOnSwitch(target);
  const summary = target.type === "unavailable" ? `Not set up on ${PLATFORM_NAMES[platform]}` : targetSummary(target);
  const healthIcon: IconName | null = health.kind === "ok" ? "check" : health.kind === "missing" ? "warn" : null;
  return (
    <li className={`item${dragging ? " dragging" : ""}`} data-k={item.id}>
      <div className="item-row">
        <button
          type="button"
          className="grip"
          aria-label={`Move ${item.label}. Use the arrow keys.`}
          onClick={focusAfterClick}
          onKeyDown={onKey}
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onPointerUp={onPointerUp}
          onPointerCancel={onPointerCancel}
          onLostPointerCapture={onPointerCancel}
        >
          <Grip />
        </button>
        {target.type === "app" ? <AppTile name={item.label} app={target.app} /> : <span className="item-ic"><Icon name={target.type === "unavailable" ? "info" : TARGET_ICONS[target.type]} /></span>}
        <div className="item-txt">
          <b>{item.label}{target.type !== "app" && rerun && <span className="item-pill">Reruns on Switch</span>}</b>
          <span>{summary}</span>
        </div>
        <span className={`hc ${health.kind === "ok" ? "ok" : health.kind === "off" ? "off" : "warn"}`}>
          {healthIcon && <Icon name={healthIcon} />}
          {health.kind === "off" ? "Skipped here" : health.text}
        </span>
        <button ref={edit} type="button" className="link-btn" aria-expanded={open} aria-label={`${open ? "Done editing" : "Edit"} ${item.label}`} onClick={onToggle}>
          {open ? "Done" : "Edit"}
        </button>
        <button type="button" className="icon-btn rm" aria-label={`Remove ${item.label}`} onClick={onRemove}>
          <Icon name="x" />
        </button>
      </div>
      {health.kind === "missing" && target.type === "app" && !choosing && (
        <div className="fixrow">
          <Icon name="warn" />
          <p>{item.label} isn't installed on {hereName(platform)}. Nimble skips it when you launch.</p>
          <button ref={chooser} type="button" className="btn sm" onClick={() => setChoosing(true)}>Choose another app</button>
          <button type="button" className="btn sm ghost" onClick={onRemove}>Remove</button>
        </div>
      )}
      {choosing && (
        <div className="fixrow column">
          <AppPicker platform={platform} title="Choose another app" onClose={() => setChoosing(false)} onPick={(label, app, args) => {
            onChange({ ...item, label, targets: { ...item.targets, [platform]: targetFor({ app, args }) } }, false);
            setChoosing(false);
          }} />
        </div>
      )}
      {health.kind === "off" && !open && (
        <div className="fixrow">
          <Icon name="info" />
          <p>Not set up on {PLATFORM_NAMES[platform]}, so it's skipped here.</p>
          <button type="button" className="btn sm" onClick={onToggle}>Set it up</button>
        </div>
      )}
      {open && (
        <div className="item-plat">
          <div className="field wide">
            <label htmlFor={`${ids}-name`}>Name</label>
            <input id={`${ids}-name`} type="text" value={item.label} autoComplete="off" aria-invalid={!item.label.trim()}
              aria-describedby={item.label.trim() ? undefined : `${ids}-name-problem`} onChange={(e) => onChange({ ...item, label: e.target.value })} />
            {!item.label.trim() && <p className="msg bad" id={`${ids}-name-problem`}>Give it a name.</p>}
          </div>
          <div className="wide item-target">
            <TargetFields
              target={target}
              platform={platform}
              chooseFolder
              onChange={(next) => onChange({ ...item, targets: { ...item.targets, [platform]: next } })}
            />
          </div>
          {onToggleRerun && canRerun && (
            <label className="item-rerun">
              <input
                type="checkbox"
                checked={rerun}
                onChange={(e) => onToggleRerun(e.target.checked)}
              />
              <span>Run again on Switch</span>
            </label>
          )}
        </div>
      )}
    </li>
  );
}
