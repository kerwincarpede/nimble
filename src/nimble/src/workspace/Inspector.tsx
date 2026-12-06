import { useEffect, useEffectEvent, useId, useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import { createPortal } from "react-dom";
import Dialog from "../app/Dialog";
import FileText from "../app/FileText";
import { Icon } from "../app/icons";
import Menu from "../app/Menu";
import { useHost } from "../app/platform";
import { useToast } from "../app/toast";
import type { LeaderFocus } from "../leader/LeaderPage";
import { FoldControl } from "../leader/foldControl";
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
import { DeskTag } from "./DeskTag";
import { WorkspacePicker } from "./Destinations";
import type { Health } from "./health";
import BenchOrder from "./BenchOrder";
import { BenchSaveRecovery, BenchSaveStatus } from "./BenchSaveState";
import Plate from "./Plate";
import {
  appsOf, canRearrange, canRerunOnSwitch, duplicateName, moveItem, plural, removeProfileItem, restoreProfileItem, toggleProfileRerun, type AddKind,
} from "./profile";
import RunProgress from "./RunProgress";
import { Activity, LeaderCutsSection } from "./Sections";
import { sameTopology } from "./layouts";
import { isExcludedItem, useExcludedApps } from "./rules";
import type { SaveState } from "./useWorkspaces";

const ADD_TITLES: Record<AddKind, string> = { app: "Choose apps", folder: "Add a folder", url: "Add a website", command: "Add a command" };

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
  failures: Map<string, string>;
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
  const apps = appsOf(profile.items, platform).length > 0;
  const savedPlaces = layouts.some(({ placements }) => placements.some(({ itemId }) => profile.items.some(({ id }) => id === itemId)));
  const windowsHint = !apps ? "Opens everything in order."
    : wayland && profile.waylandCommand ? "Opens everything in order, then runs your compositor command."
    : !wayland && savedPlaces ? "Opens everything in order, then puts each window in its saved place."
    : "Opens everything in order. Windows open wherever their apps put them.";
  const launchHint = runBlocked ?? (profile.items.length ? windowsHint : "Add something to open first.");
  const switchHint = runBlocked ?? (apps ? "Opens only what isn't running. Open windows stay where they are." : "Runs only the items set to run again on Switch.");
  const rearrangeHint = runBlocked ?? (rearrange ? "Moves open windows back to their saved places. Opens nothing."
    : !apps ? "Add an app first."
    : wayland ? "Add a compositor command to rearrange windows on Wayland." : "Save a window position first.");
  const [hinted, setHinted] = useState<"launch" | "switch" | "rearrange">("launch");
  const hints = { launch: launchHint, switch: switchHint, rearrange: rearrangeHint };
  const hintOn = (mode: keyof typeof hints) => ({
    onMouseEnter: () => setHinted(mode), onFocus: () => setHinted(mode), onMouseLeave: () => setHinted("launch"), onBlur: () => setHinted("launch"),
  });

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
  const escapeBack = useEffectEvent((event: globalThis.KeyboardEvent) => {
    if (event.key !== "Escape" || event.defaultPrevented || renaming || (props.compact ? !sheetVisible : !selectedItem)) return;
    const focused = document.activeElement;
    if (focused && focused !== document.body) return;
    if (document.querySelector('[aria-modal="true"], [role="menu"], .dropdown-list')) return;
    closeDetails();
  });
  useEffect(() => {
    const listen = (event: globalThis.KeyboardEvent) => escapeBack(event);
    document.addEventListener("keydown", listen);
    return () => document.removeEventListener("keydown", listen);
  }, []);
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

  const hasApps = !wayland && apps;
  const placed = wayland ? 0 : layout?.placements.filter(({ itemId }) => profile.items.some(({ id }) => id === itemId)).length ?? 0;
  const remove = () => { setSelected(null); setSheetOpen(false); setDeleting(true); };
  const order = (
      <BenchOrder key="order" heading={orderHeading} query={query} onQuery={setQuery}
        itemRef={(id, element) => { if (element) orderButtons.current.set(id, element); else orderButtons.current.delete(id); }} profile={profile} platform={platform} wayland={wayland} layout={layout} displays={displays}
        excluded={excluded} health={props.health} failed={(id) => props.failures.has(id)} selected={selected?.itemId} onSelect={selectItem}
        onReorder={(items) => props.onChange({ ...profile, items })} add={<AddMenu onChoose={setAdding} />}
        editor={adding && createPortal(<Dialog title={ADD_TITLES[adding]} eyebrow={profile.name}
          className={adding === "app" ? "bench-app-dialog" : "bench-add-dialog"} onClose={() => setAdding(null)}><div className="dlg-body"><Adder bare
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
        /></div></Dialog>, document.body)} />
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
        hidden={props.compact && !sheetVisible} aria-label={selectedItem ? "Item details" : "Bench settings"}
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
          <button type="button" className="btn sm" onClick={closeDetails}>Done</button>
        </header>}
        {!props.compact && <div className="bench-details-top">
          {selectedItem ? <><button type="button" className="btn sm ghost" aria-label={`Back to ${profile.name} settings`} onClick={closeDetails}><Icon name="back" />Bench settings</button><kbd className="kc xs" title="Escape also goes back">esc</kbd></>
            : <p className="bench-eyebrow">Bench settings</p>}
          <FoldControl.Consumer>{(fold) => fold}</FoldControl.Consumer>
        </div>}
        {selectedItem ? <BenchDetails key={selectedItem.id} item={selectedItem} profile={profile} platform={platform} wayland={wayland} layout={layout} placement={placement}
          displays={displays} deskNames={props.deskNames ?? null} excluded={isExcludedItem(excluded, platform, selectedItem)} health={props.health(selectedItem)} failure={props.failures.get(selectedItem.id)} heading={detailsHeading}
          onChoose={(placementId) => { setMapLayer(null); setSelected({ itemId: selectedItem.id, placementId }); }} onLayout={saveLayout}
          onTarget={(target, label) => setTarget(selectedItem, platform, target, label)} onName={(label) => updateItem({ ...selectedItem, label })}
          onRerun={(enabled) => props.onChange(toggleProfileRerun(profile, selectedItem.id, enabled))}
          onRemove={() => removeItem(selectedItem)} onAdjust={adjust}
          onShowOrder={() => showItem(selectedItem.id)} onShowMap={showWindow} orderFiltered={!!query.trim()}
          onMove={(to) => props.onEdit((current) => {
            const from = current.items.findIndex(({ id }) => id === selectedItem.id);
            return { ...current, items: moveItem(current.items, from, to) };
          })} />
        : <>
          <section aria-label="When it finishes">
            <h2 ref={settingsHeading} tabIndex={-1}>When it finishes</h2>
            <WorkspacePicker label="Landing Workspace" empty="Stay where you are" names={props.deskNames ?? null} value={profile.landingDesk}
              onChange={(landingDesk) => props.onChange({ ...profile, landingDesk })} />
            <p className="bench-help">After a launch or switch, Nimble shows this Workspace. Each window still goes to its own place.</p>
          </section>
          <LeaderCutsSection profile={profile} onShowLeader={props.onShowLeader} />
          <Activity profileId={profile.id} version={props.activityVersion} />
          {!props.compact && <section className="row">
            <button type="button" className="btn sm" onClick={props.onDuplicate}><Icon name="copy" />Duplicate</button>
            <button type="button" className="btn sm danger" onClick={remove}><Icon name="trash" />Delete…</button>
          </section>}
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
            {plural(profile.items.length, "thing")}{placed > 0 && ` · ${plural(placed, "window")} placed`} · <BenchSaveStatus save={save} />
          </p>
        </div>
      </div>
      <div className="wi-actions" role="group" aria-label="Run this Bench">
        <button type="button" className="btn ink" disabled={blocked || !profile.items.length} {...hintOn("launch")} title={launchHint} aria-description={launchHint} onClick={props.onLaunch}>
          <Icon name="launch" />
          Launch
        </button>
        <button type="button" className="btn" disabled={blocked || !profile.items.length} {...hintOn("switch")} title={switchHint} aria-description={switchHint} onClick={props.onSwitch}>
          <Icon name="follow" />
          Switch
        </button>
        <button type="button" className="btn" disabled={blocked || !rearrange} {...hintOn("rearrange")} title={rearrangeHint} aria-description={rearrangeHint} onClick={props.onRearrange}>
          <Icon name="tiles" />
          Rearrange
        </button>
        <Menu label={`More for ${profile.name}`} className="icon-btn" align="end" items={[
          { label: "Rename", icon: "edit", onSelect: startRename },
          ...(props.compact ? [{ label: "Bench settings", icon: "config" as const, onSelect: openSettings }] : []),
          { label: wayland ? "Compositor command…" : "Arrange windows…", icon: "tiles", onSelect: adjust },
          { label: "Duplicate", icon: "copy", onSelect: props.onDuplicate },
          { label: "Delete…", icon: "trash", danger: true, separatorBefore: true, onSelect: remove },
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
      <p className="bench-hint">{hints[hinted]}{hinted === "launch" && !runBlocked && profile.items.length > 0 && profile.landingDesk && <> You finish in <DeskTag name={profile.landingDesk} />.</>}</p>
      {props.damaged && <p className="notice bad" role="alert"><Icon name="warn" /><FileText text={props.damaged} /></p>}
      <BenchSaveRecovery save={save} onRetry={props.onRetrySave} onDiscard={props.onDiscardEdits} />
      {deleting && (
        <div className="confirm" role="alert">
          <p>Delete <b>{profile.name}</b>? {keys.length ? "Its Leader Cuts keys stop working." : "This can't be undone."}</p>
          <button type="button" className="btn sm danger" onClick={props.onDelete}>Delete</button>
          <button type="button" className="btn sm" autoFocus onClick={() => setDeleting(false)}>Keep</button>
        </div>
      )}
      <div className={`bench-board${placed ? " has-positions" : ""}`}>
        {hasApps ? [arrangement, order] : [order, arrangement]}
      </div>
      </div>
      {props.compact && details}
    </div>
    </section>
    } second={!props.compact && details} />
  );
}
