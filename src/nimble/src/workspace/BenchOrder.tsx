import { useId, type KeyboardEvent, type ReactNode, type Ref } from "react";
import { Grip, Icon } from "../app/icons";
import { AppTile } from "../runtime/TargetFields";
import { PLATFORM_NAMES, type Action, type Platform, type Target } from "../runtime/types";
import type { Displays, Profile, SavedLayout } from "./api";
import { placementLabel } from "./benchMapGeometry";
import type { Health } from "./health";
import { canRerunOnSwitch, TARGET_ICONS, targetSummary } from "./profile";
import { EXCLUDED_LABEL, isExcludedItem, type ExcludedApps } from "./rules";
import { useItemOrder } from "./useItemOrder";

const KINDS: Record<Target["type"], string> = {
  app: "App",
  folder: "Folder",
  url: "Website",
  urls: "Websites",
  command: "Command",
  unavailable: "Unavailable",
};

export function BenchItemTile({ item, platform }: { item: Action; platform: Platform }) {
  const { type } = item.targets[platform];
  return type === "app" ? <AppTile name={item.label} /> : <span className="item-ic"><Icon name={type === "unavailable" ? "info" : TARGET_ICONS[type]} /></span>;
}

interface Props {
  profile: Profile;
  platform: Platform;
  wayland: boolean;
  layout?: SavedLayout;
  displays: Displays | null;
  excluded: ExcludedApps;
  health: (item: Action) => Health;
  selected?: string;
  onSelect: (itemId: string) => void;
  onReorder: (items: Action[]) => void;
  add: ReactNode;
  editor: ReactNode;
  heading: Ref<HTMLHeadingElement>;
  itemRef: (itemId: string, element: HTMLButtonElement | null) => void;
  query: string;
  onQuery: (query: string) => void;
}

export default function BenchOrder({ profile, platform, wayland, layout, displays, excluded, health, selected, onSelect, onReorder, add, editor, heading, itemRef, query, onQuery }: Props) {
  const id = useId();
  const filter = query.trim().toLowerCase();
  const live = displays?.platform === platform ? displays.displays : [];
  const { items } = profile;
  const { list, shown, dragging, announce, move, startDrag, moveDrag, endDrag, cancelDrag } = useItemOrder<HTMLOListElement>(items, onReorder);
  const showSearch = items.length >= 9 || !!query;
  const rows = shown.map((item, index) => {
    const target = item.targets[platform];
    const app = target.type === "app";
    const places = app && layout && !wayland ? layout.placements.filter((placement) => placement.itemId === item.id)
      .map((placement) => [placement.title, placementLabel(placement, layout, live)].filter(Boolean).join(" · ")) : [];
    const position = wayland ? profile.waylandCommand ? "Compositor command" : "Position set by your compositor" : "No saved position";
    const where = app ? places[0] ?? position : target.type === "unavailable" ? `Not set up on ${PLATFORM_NAMES[platform]}` : targetSummary(target);
    const haystack = [item.label, KINDS[target.type], where, targetSummary(target), ...places].join(" ").toLowerCase();
    const matches = !filter || filter.split(/\s+/).every((term) => haystack.includes(term));
    return { item, index, where, places, matches };
  }).filter(({ matches }) => matches);
  const modifier = platform === "macos" ? "⌥" : "Alt";
  const reorder = (event: KeyboardEvent<HTMLButtonElement>, index: number, altRequired: boolean) => {
    if (filter || (altRequired && !event.altKey) || (event.key !== "ArrowUp" && event.key !== "ArrowDown")) return;
    const destination = index + (event.key === "ArrowUp" ? -1 : 1);
    event.preventDefault();
    if (destination < 0 || destination >= items.length) return;
    const button = event.currentTarget;
    move(index, destination);
    requestAnimationFrame(() => {
      button.focus({ preventScroll: true });
      button.scrollIntoView?.({ block: "nearest" });
    });
  };

  return (
    <section className="wi-sec bench-order" aria-labelledby={id}>
      <header className="wi-sec-head">
        <div>
          <h2 id={id} ref={heading} tabIndex={-1} className="bench-section-title">What opens <span className="count" aria-hidden="true">{items.length}</span></h2>
          {items.length > 1 && <p className="sub">{filter ? "Clear the search to reorder." : <>Drag a handle or press <kbd className="kc xs">{modifier}</kbd> <kbd className="kc xs">↑</kbd> <kbd className="kc xs">↓</kbd> to reorder.</>}</p>}
        </div>
        <div className="row bench-order-tools">
          {showSearch && (
            <label className="bench-order-search">
              <Icon name="search" />
              <span className="visually-hidden">Find an item</span>
              <input type="search" placeholder="Find an item" value={query} onChange={(event) => onQuery(event.target.value)} onKeyDown={(event) => {
                if (event.key === "Escape" && query) {
                  event.preventDefault();
                  event.stopPropagation();
                  onQuery("");
                }
              }} />
            </label>
          )}
          {add}
        </div>
      </header>
      {editor}
      {filter && <div className="row spread"><p className="sub" role="status">{rows.length ? `${rows.length} of ${items.length} items` : "No matching items."}</p><button type="button" className="link-btn" onClick={() => onQuery("")}>Clear search</button></div>}
      {items.length > 0 ? (
        <ol className="bench-items" ref={list} aria-label="Things to open">
          {rows.map(({ item, index, where, places }) => {
            const status = health(item);
            const target = item.targets[platform];
            const isExcluded = isExcludedItem(excluded, platform, item);
            const reruns = canRerunOnSwitch(target) && profile.rerunOnSwitch?.includes(item.id);
            return (
              <li key={item.id} data-k={item.id} value={index + 1} className={dragging === item.id ? "dragging" : undefined}>
                <button type="button" className="grip" disabled={!!filter || items.length < 2} aria-label={`Move ${item.label}. Use the arrow keys.`}
                  onKeyDown={(event) => reorder(event, index, false)}
                  onPointerDown={(event) => startDrag(event, item.id)} onPointerMove={moveDrag} onPointerUp={endDrag}
                  onPointerCancel={cancelDrag} onLostPointerCapture={cancelDrag}><Grip /></button>
                <button ref={(element) => itemRef(item.id, element)} type="button" className="bench-order-item" aria-pressed={selected === item.id} aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown"
                  aria-label={`${index + 1}. ${item.label}, ${where}${isExcluded ? `, ${EXCLUDED_LABEL}` : status.kind === "ok" ? "" : `, ${status.text}`}`}
                  title={places.length ? places.join("\n") : where} onClick={() => onSelect(item.id)} onKeyDown={(event) => reorder(event, index, true)}>
                  <span className="bench-item-index" aria-hidden="true">{index + 1}</span>
                  <BenchItemTile item={item} platform={platform} />
                  <span className="item-txt"><b>{item.label}</b><span>{where}{places.length > 1 && ` · +${places.length - 1} windows`}</span></span>
                  {reruns && <span className="item-pill">Reruns on switch</span>}
                  {isExcluded ? <span className="hc warn">{EXCLUDED_LABEL}</span> : status.kind !== "ok" && <span className={`hc ${status.kind === "off" ? "off" : "warn"}`}>{status.kind === "off" ? "Skipped here" : status.text}</span>}
                  <Icon name="chev" />
                </button>
              </li>
            );
          })}
        </ol>
      ) : <p className="insp-empty">Nothing here yet. Choose Add to pick an app, folder, website or command.</p>}
      <p className="visually-hidden" role="status">{announce}</p>
    </section>
  );
}
