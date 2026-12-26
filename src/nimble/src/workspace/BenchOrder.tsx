import { useId, type KeyboardEvent, type PointerEvent, type ReactNode, type Ref } from "react";
import { Switch } from "../app/controls";
import { focusAfterClick } from "../app/focusAfterClick";
import Menu from "../app/Menu";
import { Grip, Icon } from "../app/icons";
import { AppTile } from "../runtime/TargetFields";
import { PLATFORM_NAMES, type Action, type Platform } from "../runtime/types";
import type { Displays, Placement, Profile, SavedLayout } from "./api";
import { placementLabel, shortPosition } from "./benchMapGeometry";
import { DeskTag } from "./DeskTag";
import type { Health } from "./health";
import { displayLabel, folderName, previewWindows } from "./layouts";
import { canRerunOnSwitch, isOff, KIND_NAMES, plural, TARGET_ICONS, targetSummary } from "./profile";
import { EXCLUDED_LABEL, isExcludedItem, type ExcludedApps } from "./rules";
import { useItemOrder } from "./useItemOrder";

export function BenchItemTile({ item, platform, size = 30 }: { item: Action; platform: Platform; size?: number }) {
  const target = item.targets[platform];
  if (target.type === "app") return <AppTile name={item.label} app={target.app} size={size} />;
  if (target.type === "unavailable") return <AppTile name={item.label} size={size} />;
  return <span className="bench-kind-tile" style={{ width: size, height: size }}><Icon name={target.type === "command" ? "shell" : TARGET_ICONS[target.type]} /></span>;
}

function PlaceLine({ placement, display }: { placement: Placement; display: string }) {
  return <>{placement.desk && <>In <DeskTag name={placement.desk} /> · </>}{placement.title && `${placement.title} · `}{display} · {shortPosition(placement.rect)}</>;
}

interface Props {
  profile: Profile;
  platform: Platform;
  wayland: boolean;
  compact: boolean;
  layout?: SavedLayout;
  displays: Displays | null;
  excluded: ExcludedApps;
  health: (item: Action) => Health;
  failed: (itemId: string) => boolean;
  selected?: string;
  onSelect: (itemId: string, pointerClick: boolean) => void;
  onEdit: (itemId: string) => void;
  onRemove: (item: Action) => void;
  onShowMap: (placementId: string) => void;
  onReorder: (items: Action[]) => void;
  onEnabled: (itemId: string, enabled: boolean) => void;
  order: Action[] | null;
  dragging?: string;
  onDrag: (event: PointerEvent<HTMLElement>, item: Action) => void;
  add: ReactNode;
  editor: ReactNode;
  heading: Ref<HTMLHeadingElement>;
  itemRef: (itemId: string, element: HTMLButtonElement | null) => void;
  query: string;
  onQuery: (query: string) => void;
}

export default function BenchOrder({ profile, platform, wayland, compact, layout, displays, excluded, health, failed, selected, onSelect, onEdit, onRemove, onShowMap, onReorder, onEnabled, order, dragging, onDrag, add, editor, heading, itemRef, query, onQuery }: Props) {
  const id = useId();
  const filter = query.trim().toLowerCase();
  const live = displays?.platform === platform ? displays.displays : [];
  const preview = layout && previewWindows(layout, live);
  const { items } = profile;
  const { list, shown, announce, move } = useItemOrder<HTMLOListElement>(order ?? items, onReorder);
  const showSearch = items.length >= 9 || !!query;
  const rows = shown.map((item, index) => {
    const target = item.targets[platform];
    const app = target.type === "app";
    const saved = app && layout && !wayland ? layout.placements.filter((placement) => placement.itemId === item.id) : [];
    const places = saved.map((placement) => [placement.title, layout && placementLabel(placement, layout, live)].filter(Boolean).join(" · "));
    const position = wayland ? profile.waylandCommand ? "Compositor command" : "Position set by your compositor" : "No saved position";
    const where = app ? places[0] ?? position : target.type === "unavailable" ? `Not set up on ${PLATFORM_NAMES[platform]}` : targetSummary(target);
    const haystack = [item.label, KIND_NAMES[target.type], where, targetSummary(target), ...places, ...saved.map(({ rect }) => shortPosition(rect))].join(" ").toLowerCase();
    const matches = !filter || filter.split(/\s+/).every((term) => haystack.includes(term));
    return { item, index, where, places, saved, matches };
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
    <section className="bench-section bench-order" aria-labelledby={id}>
      <header className="bench-section-head">
        <div>
          <h2 id={id} ref={heading} tabIndex={-1} className="bench-section-title">What opens <span className="count" aria-hidden="true">{items.length}</span></h2>
          <p>{items.length < 2 ? "Apps, folders, websites and commands, opened in order." : filter ? "Clear the search to reorder." : <>Top to bottom. Drag a handle or press <kbd className="kc xs">{modifier}</kbd> <kbd className="kc xs">↑</kbd> <kbd className="kc xs">↓</kbd> to reorder.</>}</p>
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
      {filter && <div className="row spread bench-filter"><p role="status">{rows.length ? `${rows.length} of ${plural(items.length, "item")}` : "No matching items."}</p><button type="button" className="link-btn" onClick={() => onQuery("")}>Clear search</button></div>}
      {items.length > 0 ? (
        <ol className="bench-items" ref={list} aria-label="Things to open">
          {rows.map(({ item, index, where, places, saved }) => {
            const position = saved[0] && preview?.(saved[0]);
            const status = health(item);
            const target = item.targets[platform];
            const isExcluded = isExcludedItem(excluded, platform, item);
            const off = isOff(profile, item.id);
            const folder = target.type === "app" && target.folder ? folderName(target.folder) : null;
            const reruns = canRerunOnSwitch(target) && profile.rerunOnSwitch?.includes(item.id);
            return (
              <li key={item.id} data-k={item.id} value={index + 1} className={[dragging === item.id ? "dragging" : "", off ? "off" : ""].filter(Boolean).join(" ") || undefined}>
                <button type="button" className="grip" disabled={(!!filter || items.length < 2) && target.type !== "app"} aria-label={`Move ${item.label}${filter || items.length < 2 ? "" : ". Use the arrow keys."}`}
                  onClick={focusAfterClick} onKeyDown={(event) => reorder(event, index, false)} onPointerDown={(event) => onDrag(event, item)}><Grip /></button>
                <button ref={(element) => itemRef(item.id, element)} type="button" className="bench-order-item" aria-pressed={selected === item.id} aria-keyshortcuts={filter || items.length < 2 ? undefined : "Alt+ArrowUp Alt+ArrowDown"}
                  aria-label={`${index + 1}. ${item.label}, ${where}${folder ? `, folder ${folder}` : ""}${off ? ", Off" : isExcluded ? `, ${EXCLUDED_LABEL}` : status.kind === "ok" ? "" : `, ${status.text}`}${!off && failed(item.id) ? ", Failed last run" : ""}`}
                  title={places.length ? places.join("\n") : where}
                  onPointerDown={(event) => onDrag(event, item)}
                  onClick={(event) => {
                    if (target.type !== "app" || event.detail < 2) {
                      if (event.detail === 1) focusAfterClick(event);
                      onSelect(item.id, target.type === "app" && event.detail === 1);
                    }
                  }}
                  onDoubleClick={target.type === "app" ? (event) => {
                    event.currentTarget.focus({ preventScroll: true });
                    onEdit(item.id);
                  } : undefined}
                  onKeyDown={(event) => reorder(event, index, true)}>
                  <span className="bench-item-index" aria-hidden="true">{index + 1}</span>
                  <BenchItemTile item={item} platform={platform} />
                  <span className="bench-row-text"><b>{item.label}</b><small>
                    {folder && <><span className="mono">{folder}</span> · </>}
                    {saved[0] && layout && position?.id ? <><PlaceLine placement={saved[0]} display={`${position.fallback ? "Preview on " : ""}${displayLabel(position.id, layout, live)}`} />{saved.length > 1 && ` · +${saved.length - 1} more`}</>
                      : target.type === "app" ? `App · ${where.charAt(0).toLowerCase()}${where.slice(1)}` : <>{target.type !== "unavailable" && `${KIND_NAMES[target.type]} · `}<span className="mono">{where.replace(/^https?:\/\//, "")}</span></>}
                  </small></span>
                  {off ? <span className="bench-chip off">Off</span>
                    : isExcluded ? <span className="bench-chip warn">{EXCLUDED_LABEL}</span>
                    : status.kind === "off" ? <span className="bench-chip off">Not set up here</span>
                    : status.kind === "missing" ? <span className="bench-chip warn" title={status.text}><Icon name="warn" />Not installed</span>
                    : failed(item.id) ? <span className="bench-chip bad"><Icon name="warn" />Failed last run</span>
                    : reruns && <span className="bench-chip">Reruns on Switch</span>}
                  {target.type !== "app" && <Icon name="chev" />}
                </button>
                {target.type === "app" ? <div className="bench-row-actions">
                  {saved[0] && <button type="button" className="icon-btn" title="Show on map" aria-label={`Show ${item.label} on map`} onClick={() => onShowMap(saved[0].id)}><Icon name="display" /></button>}
                  <Menu label={`More for ${item.label}`} className="icon-btn" align="end" floating items={[
                    { label: "Edit", icon: "edit", onSelect: () => onEdit(item.id) },
                    ...(compact ? [{ label: "App details", icon: "config" as const, onSelect: () => onSelect(item.id, false) }] : []),
                    { label: "Remove from Bench", icon: "trash", danger: true, onSelect: () => onRemove(item) },
                  ]}><Icon name="more" /></Menu>
                </div> : <Switch label={`Include ${item.label} when this Bench runs`} checked={!off} onChange={(enabled) => onEnabled(item.id, enabled)} />}
              </li>
            );
          })}
        </ol>
      ) : <p className="bench-blank"><b>Nothing to open yet.</b> Choose Add to pick an app, folder, website or command.</p>}
      <p className="visually-hidden" role="status">{announce}</p>
    </section>
  );
}
