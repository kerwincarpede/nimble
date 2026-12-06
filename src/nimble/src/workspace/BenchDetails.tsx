import { useId, type ReactNode, type Ref } from "react";
import { Icon } from "../app/icons";
import { useOpenAppRules } from "../app/openAppRules";
import { TargetFields } from "../runtime/TargetFields";
import { PLATFORMS, PLATFORM_NAMES, type Action, type Platform, type Target } from "../runtime/types";
import type { Displays, Placement, Profile, SavedLayout } from "./api";
import { BenchItemTile } from "./BenchOrder";
import { displayGeometry, placementLabel, rectStyle } from "./benchMapGeometry";
import { PlacementDestination } from "./Destinations";
import type { Health } from "./health";
import { ambiguousPlacements, connectedSetup, LAYOUT_PRESETS } from "./layouts";
import { ExactPosition, PlacementPresets } from "./PlacementFields";
import { canRerunOnSwitch } from "./profile";
import { EXCLUDED_LABEL } from "./rules";

interface Props {
  item: Action;
  platform: Platform;
  wayland: boolean;
  compact: boolean;
  profile: Profile;
  layout?: SavedLayout;
  placement?: Placement;
  displays: Displays | null;
  deskNames: string[] | null;
  excluded: boolean;
  health: Health;
  heading: Ref<HTMLHeadingElement>;
  onClose: () => void;
  onChoose: (placementId: string) => void;
  onLayout: (layout: SavedLayout, quiet?: boolean) => void;
  onTarget: (platform: Platform, target: Target, label?: string) => void;
  onName: (label: string) => void;
  onRerun: (enabled: boolean) => void;
  onRemove: () => void;
  onAdjust: () => void;
  onShowOrder: () => void;
  onShowMap: (placementId: string) => void;
  orderFiltered: boolean;
  onMove: (end: "first" | "last") => void;
}

function WindowPreview({ layout, placement, displays, excluded }: { layout: SavedLayout; placement: Placement; displays: Displays | null; excluded: boolean }) {
  const live = displays?.platform === layout.platform ? displays.displays : [];
  const screen = displayGeometry(layout, live).screens.find(({ id }) => id === placement.displayId);
  if (!screen) return null;
  const label = placementLabel(placement, layout, live);
  return (
    <div className="bench-window-preview">
      <div className="bench-mini-monitor" role="img" aria-label={`Saved window position: ${label}`} style={{ aspectRatio: screen.ratio }}>
        {layout.placements.filter((other) => other.displayId === screen.id && other.id !== placement.id).map((other) => (
          <span key={other.id} className="bench-mini-other" style={rectStyle(other.rect)} />
        ))}
        <span className={`bench-mini-active${excluded ? " excluded" : ""}`} style={rectStyle(placement.rect)} />
      </div>
      <div><b>{screen.name}</b><p className="sub">{label}</p></div>
    </div>
  );
}

function WindowSection({ item, platform, wayland, layout, placement, displays, deskNames, excluded, onChoose, onLayout, onAdjust, onShowMap }: Omit<Props, "heading">) {
  const choice = useId();
  const openAppRules = useOpenAppRules();
  const live = displays?.platform === platform ? displays.displays : [];
  const matches = layout?.placements.filter(({ itemId }) => itemId === item.id) ?? [];
  const update = (patch: Partial<Placement>, quiet = false) => {
    if (!layout || !placement) return;
    onLayout({ ...layout, placements: layout.placements.map((row) => row.id === placement.id ? { ...row, ...patch } : row) }, quiet);
  };
  const add = () => {
    const next = layout ?? connectedSetup(platform, live);
    const displayId = next.displays[0];
    if (!displayId) return;
    const entry = { id: crypto.randomUUID(), itemId: item.id, title: "", displayId, rect: LAYOUT_PRESETS[1].rect };
    onLayout({ ...next, placements: [...next.placements, entry] });
    onChoose(entry.id);
  };

  let content: ReactNode;
  if (wayland) {
    content = <><p className="sub">Your compositor controls window positions on Wayland.</p>
      <div><button type="button" className="btn sm" onClick={onAdjust}>Compositor command…</button></div></>;
  } else if (layout && placement) {
    content = <>
      <WindowPreview layout={layout} placement={placement} displays={displays} excluded={excluded} />
      {matches.length > 1 && <div className="field">
        <label htmlFor={choice}>Window for {item.label}</label>
        <select id={choice} value={placement.id} onChange={(event) => onChoose(event.target.value)}>
          {matches.map((other, index) => <option key={other.id} value={other.id}>{other.title || `Window ${index + 1}`}</option>)}
        </select>
      </div>}
      {!excluded && <>
        <PlacementPresets placement={placement} onChange={update} />
        <PlacementDestination placement={placement} label={placement.title ? `${item.label} · ${placement.title}` : item.label}
          layout={layout} displays={displays} names={deskNames} onChange={update} />
      </>}
      <ExactPosition key={placement.id} name={item.label} placement={placement} disabled={excluded} onChange={update} onRemove={() => {
        onLayout({ ...layout, placements: layout.placements.filter((row) => row.id !== placement.id) });
      }} />
      <div><button type="button" className="link-btn" onClick={() => onShowMap(placement.id)}>Show on map <Icon name="chev" /></button></div>
    </>;
  } else {
    content = <>
      <p className="sub">No saved position. This window opens wherever its app puts it.</p>
      {!excluded && <div><button type="button" className="btn sm" disabled={!layout?.displays.length && !live.length} onClick={add}>
        <Icon name="plus" />Save a position
      </button></div>}
    </>;
  }

  return (
    <section className="wi-sec" aria-label="Window position">
      <h3 className="bench-section-title">Window</h3>
      {content}
      {excluded && <p className="sub">{EXCLUDED_LABEL}. Any saved position is kept. {openAppRules && <button type="button" className="link-btn" onClick={openAppRules}>Open App rules</button>}</p>}
    </section>
  );
}

export default function BenchDetails({ heading, ...props }: Props) {
  const { item, platform, profile, placement, health } = props;
  const id = useId();
  const target = item.targets[platform];
  const reruns = profile.rerunOnSwitch?.includes(item.id) ?? false;
  const index = profile.items.findIndex(({ id }) => id === item.id);
  const titleProblem = props.layout && placement && ambiguousPlacements(profile, props.layout).has(placement.id);
  return (
    <>
      <header className="bench-item-head">
        <BenchItemTile item={item} platform={platform} />
        <h2 ref={heading} tabIndex={-1}>{item.label}</h2>
        {!props.compact && <button type="button" className="icon-btn" aria-label="Close item details" title="Bench settings" onClick={props.onClose}><Icon name="x" /></button>}
      </header>
      {target.type === "app" && <WindowSection {...props} />}
      {titleProblem && <p className="notice warn"><Icon name="warn" />Give each window of this app a distinct title to place it.</p>}
      {health.kind !== "ok" && <p className="notice warn"><Icon name="warn" />{health.text}. Nimble skips this item here.</p>}
      <section className="wi-sec bench-item-target" aria-label="Item target">
        <h3 className="bench-section-title">This computer</h3>
        <div className="field">
          <label htmlFor={id}>Name</label>
          <input id={id} type="text" value={item.label} autoComplete="off" onChange={(event) => props.onName(event.target.value)} />
        </div>
        <TargetFields key={platform} target={target} platform={platform} onChange={(next, label) => props.onTarget(platform, next, label)} />
        {canRerunOnSwitch(target) && <label className="item-rerun">
          <input type="checkbox" checked={reruns} onChange={(event) => props.onRerun(event.target.checked)} />
          <span>Rerun when switching to this Bench</span>
        </label>}
        <details className="bench-other-targets">
          <summary>Other computers</summary>
          {PLATFORMS.filter((other) => other !== platform).map((other) => (
            <TargetFields key={other} target={item.targets[other]} platform={other} platformLabel={PLATFORM_NAMES[other]} browseHere={false}
              onChange={(next) => props.onTarget(other, next)} />
          ))}
        </details>
      </section>
      {profile.items.length > 1 && <section className="wi-sec" aria-label="Opening order">
        <h3 className="bench-section-title">Opening order</h3>
        <p className="sub" role="status">Position {index + 1} of {profile.items.length}</p>
        {props.orderFiltered && <p className="sub">Clear the search to reorder.</p>}
        <div className="row">
          <button type="button" className="btn sm" disabled={props.orderFiltered || index <= 0} onClick={() => props.onMove("first")}>Move to first</button>
          <button type="button" className="btn sm" disabled={props.orderFiltered || index === profile.items.length - 1} onClick={() => props.onMove("last")}>Move to last</button>
        </div>
      </section>}
      <div className="row spread">
        <button type="button" className="btn sm" onClick={props.onShowOrder}>Show in order</button>
        <button type="button" className="btn sm danger" onClick={props.onRemove}>Remove item</button>
      </div>
    </>
  );
}
