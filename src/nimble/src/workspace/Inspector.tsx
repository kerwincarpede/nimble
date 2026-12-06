import { useEffect, useId, useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import FileText from "../app/FileText";
import { Icon } from "../app/icons";
import Menu from "../app/Menu";
import { useHost } from "../app/platform";
import { useToast } from "../app/toast";
import type { LeaderFocus } from "../leader/LeaderPage";
import PanelRow from "../leader/PanelRow";
import { useLeaders } from "../leader/useLeaders";
import { workspacePaths } from "../leader/triggers";
import type { Action, Platform, Target } from "../runtime/types";
import { PLATFORMS } from "../runtime/types";
import type { Activation, Displays, Profile, SavedLayout } from "./api";
import { Adder, AddMenu } from "./AddItem";
import BenchDetails from "./BenchDetails";
import BenchMap, { type BenchSelection } from "./BenchMap";
import { closestSetup } from "./benchMapGeometry";
import { WorkspacePicker } from "./Destinations";
import type { Health } from "./health";
import BenchOrder from "./BenchOrder";
import { BenchSaveRecovery, BenchSaveStatus } from "./BenchSaveState";
import Plate from "./Plate";
import {
  appsOf, canRearrange, canRerunOnSwitch, duplicateName, metaLine, moveItem, plural, removeProfileItem, restoreProfileItem, toggleProfileRerun, type AddKind,
} from "./profile";
import RunProgress from "./RunProgress";
import { Activity, LeaderCutsSection } from "./Sections";
import { sameTopology } from "./layouts";
import { isExcludedItem, useExcludedApps } from "./rules";
import type { SaveState } from "./useWorkspaces";

interface Props {
  profile: Profile;
  profiles: Profile[];
  compact: boolean;
  detailsFold: readonly [boolean, (folded: boolean) => void];
  runError: string | null;
  damaged?: string;
  displays: Displays | null;
  deskNames?: string[] | null;
  save: SaveState;
  onRetrySave: () => void;
  onDiscardEdits: () => void;
  health: (item: Profile["items"][number]) => Health;
  activation: Activation | null;
  running: boolean;
  busy: boolean;
  arrive: boolean;
  activityVersion: number;
  onChange: (profile: Profile, options?: { quiet?: boolean }) => void;
  onEdit: (edit: (profile: Profile) => Profile) => void;
  onLaunch: () => void;
  onSwitch: () => void;
  onRearrange: () => void;
  onCancel: () => void;
  onDoneRun: () => void;
  onDuplicate: () => void;
  onDelete: () => void;
  onAdjust: (setup?: number) => void;
  onShowLeader: (focus: LeaderFocus) => void;
}

export default function Inspector(props: Props) {
  const { profile, profiles, displays, save, activation, running, busy, arrive } = props;
  const { platform, wayland } = useHost();
  const { config } = useLeaders();
  const toast = useToast();
  const [renaming, setRenaming] = useState(false);
  const [name, setName] = useState(profile.name);
  const [deleting, setDeleting] = useState(false);
  const [selected, setSelected] = useState<BenchSelection | null>(null);
  const [query, setQuery] = useState("");
  const [mapExpanded, setMapExpanded] = useState<boolean | null>(null);
  const [mapLayer, setMapLayer] = useState<string | null>(null);
  const [sheetOpen, setSheetOpen] = useState(false);
  const [sheetExpanded, setSheetExpanded] = useState(false);
  const [pinnedHeight, setPinnedHeight] = useState(0);
  const [chosenSetup, setChosenSetup] = useState<string[] | null>(null);
  const layouts = (profile.layouts ?? []).filter((layout) => layout.platform === platform);
  const live = displays?.platform === platform ? displays.displays : [];
  const runSetup = live.length && !displays?.unavailable ? closestSetup(layouts, live.map(({ id }) => id)) : null;
  const explicitSetup = chosenSetup && layouts.find((layout) => sameTopology(layout.displays, chosenSetup));
  const layout = explicitSetup || layouts[runSetup ?? 0];
  const adjust = () => props.onAdjust(layout ? layouts.indexOf(layout) : undefined);
  const selectedItem = profile.items.find(({ id }) => id === selected?.itemId);
  const sheetVisible = props.compact && (!!selectedItem || sheetOpen);
  const itemWindows = layout?.placements.filter(({ itemId }) => itemId === selectedItem?.id) ?? [];
  const placement = itemWindows.find(({ id }) => id === selected?.placementId) ?? itemWindows[0];
  const excluded = useExcludedApps(platform, profile.items);
  const [adding, setAdding] = useState<AddKind | null>(null);
  const nameInput = useRef<HTMLInputElement>(null);
  const renameButton = useRef<HTMLButtonElement>(null);
  const detailsHeading = useRef<HTMLHeadingElement>(null);
  const settingsHeading = useRef<HTMLHeadingElement>(null);
  const pinned = useRef<HTMLDivElement>(null);
  const orderButtons = useRef(new Map<string, HTMLButtonElement>());
  const mapButtons = useRef(new Map<string, HTMLButtonElement>());
  const source = useRef<HTMLElement | null>(null);
  const orderHeading = useRef<HTMLHeadingElement>(null);
  const restoreNameFocus = useRef(false);
  const nameHintId = useId();
  const duplicate = duplicateName(profiles, name, profile.id);
  const nameProblem = !name.trim() ? "Give the Bench a name." : duplicate ? `Another Bench is called ${name.trim()}. Choose another name.` : null;
  const mine = activation?.profileId === profile.id;
  const visibleRun = activation && (mine || activation.state === "running" || activation.state === "cancelling") ? activation : null;
  const keys = workspacePaths(config?.leaders ?? [], profile.id);
  const blocked = running || busy || save.state !== "saved" || !!props.damaged;
  const rearrange = canRearrange(profile, platform, wayland);
  const runBlocked = props.damaged ?? (save.state !== "saved" ? "Save your changes before running the Bench." : null);
  const launchHint = runBlocked ?? "Open the items in order and arrange their windows.";
  const switchHint = runBlocked ?? "Open missing apps without moving open windows. Other items run again only when chosen.";
  const rearrangeHint = runBlocked ?? (rearrange ? "Move open windows into place without opening anything new."
    : wayland ? "Add a compositor command to rearrange windows on Wayland." : "Save a window position on this platform to rearrange.");


  useLayoutEffect(() => {
    if (renaming) {
      nameInput.current?.focus();
      nameInput.current?.select();
    } else if (restoreNameFocus.current) {
      renameButton.current?.focus();
      restoreNameFocus.current = false;
    }
  }, [renaming]);

  useEffect(() => {
    const area = pinned.current;
    if (!props.compact || !area) return;
    const measure = () => setPinnedHeight(area.offsetHeight);
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(measure);
    observer.observe(area);
    return () => observer.disconnect();
  }, [props.compact]);

  const startRename = () => {
    setName(profile.name);
    setRenaming(true);
  };
  const closeRename = (returnFocus: boolean) => {
    restoreNameFocus.current = returnFocus;
    setRenaming(false);
  };
  const commitName = (returnFocus: boolean) => {
    if (nameProblem) {
      if (returnFocus) nameInput.current?.focus();
      return;
    }
    closeRename(returnFocus);
    if (name.trim() !== profile.name) props.onChange({ ...profile, name: name.trim() });
  };

  const focusDetailsHeading = (heading: () => HTMLHeadingElement | null) => {
    const before = document.activeElement;
    requestAnimationFrame(() => {
      const active = document.activeElement;
      const focusMoved = active !== before && active !== document.body && before?.isConnected;
      if (!focusMoved && !active?.closest('[aria-modal="true"], [role="menu"]')) heading()?.focus({ preventScroll: true });
    });
  };
  const revealDetails = (next: BenchSelection) => {
    if (document.activeElement instanceof HTMLElement && !document.activeElement.closest(".bench-details")) {
      source.current = document.activeElement;
    }
    setSelected(next);
    props.detailsFold[1](false);
    focusDetailsHeading(() => detailsHeading.current);
  };
  const selectItem = (itemId: string) => {
    setMapLayer(null);
    revealDetails({ itemId });
  };
  const openSettings = () => {
    source.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setSelected(null);
    setSheetOpen(true);
    props.detailsFold[1](false);
    focusDetailsHeading(() => settingsHeading.current);
  };
  const closeDetails = () => {
    setSelected(null);
    setSheetOpen(false);
    setSheetExpanded(false);
    requestAnimationFrame(() => (source.current?.isConnected ? source.current : orderHeading.current)?.focus({ preventScroll: true }));
  };
  const showItem = (itemId: string) => {
    setQuery("");
    if (props.compact) {
      setSelected(null);
      setSheetOpen(false);
      setSheetExpanded(false);
    }
    requestAnimationFrame(() => {
      const button = orderButtons.current.get(itemId);
      button?.focus({ preventScroll: true });
      button?.scrollIntoView?.({ block: "nearest" });
    });
  };
  const showWindow = (placementId: string) => {
    setMapExpanded(true);
    setMapLayer(null);
    if (props.compact) {
      setSelected(null);
      setSheetOpen(false);
      setSheetExpanded(false);
    }
    requestAnimationFrame(() => {
      const button = mapButtons.current.get(placementId);
      button?.focus({ preventScroll: true });
      button?.scrollIntoView?.({ block: "nearest" });
    });
  };
  const saveLayout = (next: SavedLayout, quiet = false) => {
    const existing = profile.layouts ?? [];
    props.onChange({ ...profile, layouts: layout ? existing.map((other) => other === layout ? next : other) : [...existing, next] }, { quiet });
  };
  const updateItem = (next: Action, targetPlatform?: Platform) => {
    const items = profile.items.map((item) => item.id === next.id ? next : item);
    const layouts = targetPlatform && next.targets[targetPlatform].type !== "app"
      ? profile.layouts?.map((layout) => layout.platform === targetPlatform ? { ...layout, placements: layout.placements.filter((placement) => placement.itemId !== next.id) } : layout)
      : profile.layouts;
    const updated = { ...profile, items, layouts };
    const retained = PLATFORMS.some((other) => canRerunOnSwitch(next.targets[other]));
    props.onChange(!retained && profile.rerunOnSwitch?.includes(next.id) ? toggleProfileRerun(updated, next.id, false) : updated, { quiet: true });
  };
  const setTarget = (item: Action, targetPlatform: Platform, target: Target, label = item.label) => {
    updateItem({ ...item, label, targets: { ...item.targets, [targetPlatform]: target } }, targetPlatform);
  };
  const removeItem = (item: Action) => {
    props.onChange(removeProfileItem(profile, item.id));
    closeDetails();
    toast(`Removed ${item.label}`, "info", { label: "Undo", run: () => props.onEdit((current) => restoreProfileItem(current, profile, item)) });
  };

  const hasPositions = !wayland && !!layout?.placements.length;
  const order = (
      <BenchOrder key="order" heading={orderHeading} query={query} onQuery={setQuery}
        itemRef={(id, element) => { if (element) orderButtons.current.set(id, element); else orderButtons.current.delete(id); }} profile={profile} platform={platform} wayland={wayland} layout={layout} displays={displays}
        excluded={excluded} health={props.health} selected={selected?.itemId} onSelect={selectItem}
        onReorder={(items) => props.onChange({ ...profile, items })} add={<AddMenu onChoose={setAdding} />}
        editor={adding && <Adder
          kind={adding}
          taken={appsOf(profile.items, platform)}
          onClose={() => setAdding(null)}
          onAdd={(item) => {
            props.onEdit((current) => ({ ...current, items: [...current.items, item] }));
            setAdding(null);
            toast(`Added ${item.label} to ${profile.name}`);
          }}
          onAddMany={(items) => {
            props.onEdit((current) => ({ ...current, items: [...current.items, ...items] }));
            setAdding(null);
            toast(`Added ${plural(items.length, "app")} to ${profile.name}`);
          }}
        />} />
  );
  const arrangement = (
      <BenchMap key="map" profile={profile} platform={platform} wayland={wayland} displays={displays} layouts={layouts} layout={layout} runSetup={runSetup} excluded={excluded} selected={selectedItem ? { itemId: selectedItem.id, placementId: placement?.id } : null} onSelect={revealDetails}
        expanded={mapExpanded} onExpand={setMapExpanded} layer={mapLayer} onLayer={setMapLayer}
        windowRef={(id, element) => { if (element) mapButtons.current.set(id, element); else mapButtons.current.delete(id); }}
        onSetup={(index) => {
          setChosenSetup(index === null ? null : layouts[index]?.displays ?? null);
          setSelected((before) => before && { itemId: before.itemId });
        }} onAdjust={adjust} onShowOrder={() => {
          orderHeading.current?.focus({ preventScroll: true });
          orderHeading.current?.scrollIntoView?.({ block: "start" });
        }} />
  );

  const details = (
      <aside className={`bench-details${props.compact ? " bench-sheet" : ""}${sheetExpanded ? " expanded" : ""}`}
        hidden={props.compact && !sheetVisible} aria-label={selectedItem ? "Item details" : "Bench details"}
        style={props.compact ? { "--bench-pinned-height": `${pinnedHeight}px` } as CSSProperties : undefined}
        onKeyDown={(event) => {
          if (event.key === "Escape" && (props.compact || selectedItem)) {
            event.stopPropagation();
            closeDetails();
          }
        }}>
        {props.compact && <header className="bench-sheet-toolbar">
          <button type="button" className="btn sm ghost" aria-expanded={sheetExpanded} onClick={() => setSheetExpanded(!sheetExpanded)}>
            <Icon name={sheetExpanded ? "down" : "up"} />{sheetExpanded ? "Shrink details" : "Expand details"}
          </button>
          <button type="button" className="icon-btn" aria-label={selectedItem ? "Close item details" : "Close Bench settings"} onClick={closeDetails}><Icon name="x" /></button>
        </header>}
        {selectedItem ? <BenchDetails key={selectedItem.id} item={selectedItem} profile={profile} platform={platform} wayland={wayland} compact={props.compact} layout={layout} placement={placement}
          displays={displays} deskNames={props.deskNames ?? null} excluded={isExcludedItem(excluded, platform, selectedItem)} health={props.health(selectedItem)} heading={detailsHeading}
          onChoose={(placementId) => { setMapLayer(null); setSelected({ itemId: selectedItem.id, placementId }); }} onLayout={saveLayout}
          onTarget={(targetPlatform, target, label) => setTarget(selectedItem, targetPlatform, target, label)} onName={(label) => updateItem({ ...selectedItem, label })}
          onRerun={(enabled) => props.onChange(toggleProfileRerun(profile, selectedItem.id, enabled))}
          onRemove={() => removeItem(selectedItem)} onClose={closeDetails} onAdjust={adjust}
          onShowOrder={() => showItem(selectedItem.id)} onShowMap={showWindow} orderFiltered={!!query.trim()}
          onMove={(end) => props.onEdit((current) => {
            const from = current.items.findIndex(({ id }) => id === selectedItem.id);
            const to = end === "first" ? 0 : current.items.length - 1;
            return { ...current, items: moveItem(current.items, from, to) };
          })} />
        : <>
          <section className="wi-sec" aria-label="Bench settings">
            <h2 ref={settingsHeading} tabIndex={-1} className="bench-section-title">When it finishes</h2>
            <WorkspacePicker label="Landing Workspace" empty="No landing Workspace" names={props.deskNames ?? null} value={profile.landingDesk}
              onChange={(landingDesk) => props.onChange({ ...profile, landingDesk })} />
            <p className="sub">Nimble shows this Workspace after a launch or switch.</p>
          </section>
          <LeaderCutsSection profile={profile} onShowLeader={props.onShowLeader} />
          <Activity profileId={profile.id} version={props.activityVersion} />
        </>}
      </aside>
  );

  return (
    <PanelRow panel="benches-details" minRemaining={520} compact={props.compact} foldedState={props.detailsFold} first={
    <section className="insp-pane" aria-label="Selected Bench">
    <div className={`wi${arrive ? " arrive" : ""}`}>
      <div className="bench-pinned" ref={pinned}>
      <header className="wi-title">
      <div className="wi-head">
        <Plate profile={profile} size="lg" />
        <div style={{ minWidth: 0 }}>
          {renaming ? (
            <form className="bench-name-form" onSubmit={(event) => {
              event.preventDefault();
              commitName(true);
            }} onBlur={(event) => {
              if (!event.currentTarget.contains(event.relatedTarget)) commitName(false);
            }} onKeyDown={(event) => {
              if (event.key === "Enter" && event.target === nameInput.current) {
                event.preventDefault();
                commitName(true);
              }
              if (event.key === "Escape") {
                event.preventDefault();
                event.stopPropagation();
                closeRename(true);
              }
            }}>
              <div className="bench-name-field">
              <input
                ref={nameInput}
                type="text"
                className="wi-name-in"
                aria-label="Bench name"
                aria-invalid={!!nameProblem}
                aria-describedby={nameProblem ? nameHintId : undefined}
                value={name}
                maxLength={60}
                autoComplete="off"
                onChange={(e) => setName(e.target.value)}
              />
                <button type="submit" className="btn ink sm" onPointerDown={(event) => event.preventDefault()}>Save</button>
                <button type="button" className="btn sm" onPointerDown={(event) => event.preventDefault()} onClick={() => closeRename(true)}>Cancel</button>
              </div>
              {nameProblem && <p className="msg bad" role="alert" id={nameHintId}>{nameProblem}</p>}
            </form>
          ) : (
            <h1 style={{ margin: 0, fontSize: "inherit" }}>
              <button ref={renameButton} type="button" className="wi-name" title="Rename" aria-label={`${profile.name}. Rename`} onClick={startRename} onDoubleClick={startRename}>
                <span>{profile.name}</span>
                <Icon name="edit" />
              </button>
            </h1>
          )}
          <p className="wi-meta" role="status">
            {metaLine(profile, platform, wayland)} · <BenchSaveStatus save={save} />
          </p>
        </div>
      </div>
      <div className="wi-actions" role="group" aria-label="Run this Bench">
        <button type="button" className="btn ink" disabled={blocked || !profile.items.length} title={launchHint} aria-description={launchHint} onClick={props.onLaunch}>
          <Icon name="play" />
          Launch
        </button>
        <button type="button" className="btn" disabled={blocked || !profile.items.length} title={switchHint} aria-description={switchHint} onClick={props.onSwitch}>
          <Icon name="launch" />
          Switch
        </button>
        <button type="button" className="btn" disabled={blocked || !rearrange} title={rearrangeHint} aria-description={rearrangeHint} onClick={props.onRearrange}>
          <Icon name="rearrange" />
          Rearrange
        </button>
        <Menu label={`More for ${profile.name}`} className="icon-btn" align="end" items={[
          { label: "Bench settings", icon: "config", onSelect: openSettings },
          { label: "Duplicate", icon: "copy", onSelect: props.onDuplicate },
          { label: "Delete…", icon: "trash", danger: true, separatorBefore: true, onSelect: () => { setSelected(null); setSheetOpen(false); setDeleting(true); } },
        ]}><Icon name="more" /></Menu>
      </div>
      </header>
      {(props.runError || visibleRun) && <div className="bench-run-area">
        {props.runError && <p className="notice bad bench-run-error" role="alert"><Icon name="warn" /><FileText text={props.runError} /></p>}
        {visibleRun && <RunProgress key={visibleRun.id} activation={visibleRun} profile={mine ? profile : undefined}
          busy={busy} onCancel={props.onCancel} onDone={props.onDoneRun} onRecover={selectItem} />}
      </div>}
      </div>
      <div className="wi-scroll" inert={sheetVisible} aria-hidden={sheetVisible || undefined}>
      {props.damaged && <p className="notice bad" role="alert"><Icon name="warn" /><FileText text={props.damaged} /></p>}
      <BenchSaveRecovery save={save} onRetry={props.onRetrySave} onDiscard={props.onDiscardEdits} />
      {deleting && (
        <div className="confirm" role="alert">
          <p>Delete <b>{profile.name}</b>? {keys.length ? "Its Leader Cuts keys stop working." : "This can't be undone."}</p>
          <button type="button" className="btn sm danger" onClick={props.onDelete}>Delete</button>
          <button type="button" className="btn sm" autoFocus onClick={() => setDeleting(false)}>Keep</button>
        </div>
      )}
      <div className={`bench-board${hasPositions ? " has-positions" : ""}`}>
        {hasPositions ? [arrangement, order] : [order, arrangement]}
      </div>
      </div>
      {props.compact && details}
    </div>
    </section>
    } second={!props.compact && details} />
  );
}
