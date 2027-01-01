import { useEffect, useRef, useState, type PointerEvent, type ReactNode } from "react";
import { Grip, Icon } from "../app/icons";
import { useFlip } from "../app/motion";
import { useHost } from "../app/platform";
import HyperMark from "../app/HyperMark";
import { keyLabel } from "../app/keys";
import type { Profile } from "../workspace/api";
import { targetSummary } from "../workspace/profile";
import { useWorkspaces } from "../workspace/useWorkspaces";
import { KIND_ICONS, duplicateKeys, kindOf, labelOf, snippetDetail } from "./keymap";
import { keyText } from "./menuKeys";
import { benchLost, layoutMissing } from "./navigation";
import { countItems, itemPaths, triggerHelp } from "./triggers";
import type { Leader, MenuItem } from "./types";
import { useSavedSnippets } from "./useSavedSnippets";

function nameOf(item: MenuItem): string {
  return labelOf(item).trim() || (item.type === "submenu" ? "Untitled menu" : "Untitled item");
}

export interface Drop {
  menu: string[];
  index: number;
}

interface Props {
  leader: Leader;
  profiles: Profile[];
  selected: string[] | "root" | null;
  collapsed: Set<string>;
  onSelect: (path: string[] | "root") => void;
  onToggle: (path: string[]) => void;
  onMove: (from: string[], to: Drop) => void;
  hyperKey?: string;
  root?: { cap: string; name: string; help: string };
  children?: ReactNode;
}

function meta(item: MenuItem, platform: Parameters<typeof kindOf>[1], profiles: Profile[]): string {
  if (item.type === "submenu") return `${countItems(item.items)} item${countItems(item.items) === 1 ? "" : "s"}`;
  if (item.type === "snippets") return "Finds and pastes text";
  if (item.type === "snippet") return snippetDetail(item);
  if (item.type === "bench") return item.run === "back" ? "Previous Bench" : "Current Bench";
  if (item.type === "workspace") return profiles.find(({ id }) => id === item.profileId)?.name ?? "Missing Bench";
  const target = item.action.targets[platform];
  return target.type === "unavailable" ? "Not set up here" : targetSummary(target);
}

const same = (a: string[], b: string[]) => a.length === b.length && a.every((key, i) => b[i] === key);

export default function MenuTree({ leader, profiles, selected, collapsed, onSelect, onToggle, onMove, hyperKey, root: rootNode, children }: Props) {
  const { platform } = useHost();
  const root = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<{ from: string[]; drop: Drop | null } | null>(null);
  const dragging = drag !== null;
  const { saved } = useSavedSnippets(itemPaths([leader], ({ type }) => type === "snippet").length > 0);
  const benchesLoaded = !!useWorkspaces().snapshot;
  const broken = (item: MenuItem): string | null => {
    if (item.type === "snippet") return item.snippet && saved && !saved.some(({ name }) => name === item.snippet) ? "Snippet missing" : null;
    if (item.type !== "workspace" || !benchesLoaded) return null;
    return benchLost(item, profiles) ? "Bench missing" : layoutMissing(item, profiles) ? "No window layout" : null;
  };

  useEffect(() => {
    if (!dragging) return;
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      setDrag(null);
    };
    window.addEventListener("keydown", escape, true);
    return () => window.removeEventListener("keydown", escape, true);
  }, [dragging]);

  const dropAt = (event: PointerEvent): Drop | null => {
    const rows = [...(root.current?.querySelectorAll<HTMLElement>(".node[data-path]") ?? [])];
    for (const row of rows) {
      const box = row.getBoundingClientRect();
      if (event.clientY < box.top || event.clientY > box.bottom) continue;
      const path = JSON.parse(row.dataset.path ?? "[]") as string[];
      const menu = path.slice(0, -1);
      const index = Number(row.dataset.index);
      const share = (event.clientY - box.top) / box.height;
      if (row.dataset.menu === "true" && share > 0.3 && share < 0.7) return { menu: path, index: Number(row.dataset.count) };
      return { menu, index: share < 0.5 ? index : index + 1 };
    }
    return null;
  };

  const rows = (items: MenuItem[], parent: string[]): ReactNode => {
    const dup = duplicateKeys(items);
    return (
      <ul aria-label={parent.length ? undefined : "Menu items"}>
        {items.map((item, index) => {
          const path = [...parent, item.key];
          const id = JSON.stringify(path);
          const open = item.type === "submenu" && !collapsed.has(id);
          const kind = kindOf(item, platform);
          const isSelected = selected !== "root" && !!selected && same(selected, path);
          const dropping = drag?.drop && ((same(drag.drop.menu, path) && item.type === "submenu") ? " drop-into" : same(drag.drop.menu, parent) && drag.drop.index === index ? " drop-before" : same(drag.drop.menu, parent) && drag.drop.index === index + 1 && index === items.length - 1 ? " drop-after" : "");
          return (
            <li key={`${item.key}-${items.slice(0, index).filter((other) => other.key === item.key).length}`} data-k={item.key} className={drag && same(drag.from, path) ? "dragging" : undefined}>
              <div
                className={`node${isSelected ? " sel" : ""}${dropping || ""}`}
                data-path={id}
                data-index={index}
                data-menu={item.type === "submenu"}
                data-count={item.type === "submenu" ? item.items.length : 0}
                onClick={() => onSelect(path)}
              >
                <button
                  type="button"
                  className="grip"
                  aria-label={`Move ${nameOf(item)}. Use the arrow keys.`}
                  onClick={(e) => e.stopPropagation()}
                  onKeyDown={(e) => {
                    if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
                    e.preventDefault();
                    const to = index + (e.key === "ArrowUp" ? -1 : 2);
                    if (to < 0 || to > items.length) return;
                    onMove(path, { menu: parent, index: to });
                  }}
                  onPointerDown={(e) => {
                    if (e.button !== 0) return;
                    e.currentTarget.setPointerCapture?.(e.pointerId);
                    setDrag({ from: path, drop: null });
                  }}
                  onPointerMove={(e) => drag && setDrag({ from: drag.from, drop: dropAt(e) })}
                  onPointerUp={() => {
                    if (drag?.drop) onMove(drag.from, drag.drop);
                    setDrag(null);
                  }}
                  onPointerCancel={() => setDrag(null)}
                >
                  <Grip />
                </button>
                <kbd className={`kc sm${dup.has(item.key) ? " bad" : ""}`} title={dup.has(item.key) ? "Another item in this menu uses this key" : undefined}>{item.key ? keyText(item.key, platform) : "?"}</kbd>
                <span className={`node-ic ty-${kind}`}><Icon name={KIND_ICONS[kind]} /></span>
                <button type="button" className="node-label" aria-current={isSelected || undefined} onClick={(e) => {
                  e.stopPropagation();
                  onSelect(path);
                }}>
                  {nameOf(item)}
                </button>
                {broken(item) ? <span className="node-meta warn"><Icon name="warn" />{broken(item)}</span> : <span className="node-meta">{meta(item, platform, profiles)}</span>}
                {item.type === "submenu" ? (
                  <button type="button" className={`icon-btn caret${open ? " open" : ""}`} aria-expanded={open} aria-label={`${open ? "Collapse" : "Expand"} ${nameOf(item)}`} onClick={(e) => {
                    e.stopPropagation();
                    onToggle(path);
                  }}>
                    <Icon name="chev" />
                  </button>
                ) : <span />}
              </div>
              {dup.has(item.key) && items.findIndex((other) => other.key === item.key) === index && (
                <p className="msg bad dup-note" role="alert"><Icon name="warn" />Two items in this menu use {keyText(item.key, platform)}. Give one of them another key.</p>
              )}
              {open && item.items.length > 0 && <Branch items={item.items} parent={path} render={rows} />}
            </li>
          );
        })}
      </ul>
    );
  };

  return (
    <div className="tree" ref={root}>
      <div className={`node rootn${selected === "root" ? " sel" : ""}`} onClick={() => onSelect("root")}>
        {leader.trigger.mode === "hyper" ? (
          <kbd className="kc sm hyper-keycap root-key"><HyperMark size={14} />{hyperKey ?? "Hyper"}</kbd>
        ) : (
          <kbd className={`kc sm root-key${leader.trigger.key ? "" : " empty"}`}>{rootNode?.cap ?? (leader.trigger.key ? keyLabel(leader.trigger.key, platform) : "—")}</kbd>
        )}
        <span className="root-txt">
          <button type="button" className="node-label" aria-current={selected === "root" || undefined} onClick={(e) => {
            e.stopPropagation();
            onSelect("root");
          }}>
            {rootNode?.name ?? (leader.trigger.mode === "hyper" ? "Hyper key" : "Leader key")}
          </button>
          <small>{rootNode?.help ?? triggerHelp(leader.trigger, platform, hyperKey)}</small>
        </span>
      </div>
      {children}
      <Branch items={leader.items} parent={[]} render={rows} />
    </div>
  );
}

function Branch({ items, parent, render }: { items: MenuItem[]; parent: string[]; render: (items: MenuItem[], parent: string[]) => ReactNode }) {
  const holder = useRef<HTMLDivElement>(null);
  useFlip(holder, items.map((item) => item.key).join(), ":scope > ul > [data-k]");
  return <div ref={holder} className="branch">{render(items, parent)}</div>;
}
