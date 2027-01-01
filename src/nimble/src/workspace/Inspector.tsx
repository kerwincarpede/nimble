import { useEffect, useEffectEvent, useId, useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import { createPortal } from "react-dom";
import Dialog from "../app/Dialog";
import FileText from "../app/FileText";
import { ConfirmBlock } from "../app/forms";
import { Icon } from "../app/icons";
import Menu from "../app/Menu";
import { runsCompositorCommand, useHost } from "../app/platform";
import { useToast } from "../app/toast";
import type { LeaderFocus } from "../leader/LeaderPage";
import PanelRow from "../leader/PanelRow";
import { useLeaders } from "../leader/useLeaders";
import { workspacePaths } from "../leader/triggers";
import type { Action, Platform, Target } from "../runtime/types";
import { PLATFORMS } from "../runtime/types";
import type { Activation, Displays, Profile, SavedLayout } from "./api";
import { Adder, AddMenu } from "./AddItem";
import BenchDetails, { EditAppDialog } from "./BenchDetails";
import BenchMap, { type BenchSelection } from "./BenchMap";
import { DeskTag } from "./DeskTag";
import { WorkspaceLayouts, WorkspacePicker } from "./Destinations";
import type { Health } from "./health";
import BenchOrder, { BenchItemTile } from "./BenchOrder";
import { BenchSaveRecovery, BenchSaveStatus } from "./BenchSaveState";
import Plate from "./Plate";
import {
  appsOf, canRearrange, canRerunOnSwitch, duplicateName, enabledProfile, isOff, moveItem, plural, removeProfileItem, reorderItems, restoreProfileItem, setItemEnabled, thingsText, toggleProfileRerun, type AddKind,
} from "./profile";
import { isRunning, needsRunPanel } from "./run";
import RunProgress from "./RunProgress";
import { Activity, LeaderCutsSection } from "./Sections";
import { benchWorkspaceLayout, benchWorkspaces, chooseSetupDisplay, closestSetup, connectedSetup, displayLabel, sameSavedSetup, savedWorkspace, withWorkspaceLayout, workspaceControls } from "./layouts";
import { isExcludedItem, useExcludedApps } from "./rules";
import { useBenchDrag } from "./useBenchDrag";
import type { SaveState } from "./useWorkspaces";

const ADD_TITLES: Record<AddKind, string> = { app: "Choose apps", folder: "Add a folder", url: "Add a website", command: "Add a command" };

interface Props {
  profile: Profile;
  profiles: Profile[];
  compact: boolean;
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

const OPEN_LAYER = '[aria-modal="true"], [role="menu"], .dropdown-list';
const USES_ARROWS = 'input, textarea, select, [contenteditable], [role="combobox"]';
const RUN_NAMES = { onLaunch: "Launch", onSwitch: "Switch", onRearrange: "Rearrange" } as const;

export default function Inspector(props: Props) {
  const { profile, profiles, displays, save, activation, running, busy, arrive } = props;
  const host = useHost();
  const { platform } = host;
  const wayland = runsCompositorCommand(host, profile);
  const { config } = useLeaders();
  const toast = useToast();
  const [renaming, setRenaming] = useState(false);
  const [name, setName] = useState(profile.name);
  const [deleting, setDeleting] = useState(false);
  const [selected, setSelected] = useState<BenchSelection | null>(null);
  const [editingApp, setEditingApp] = useState<{ id: string; chooseApp: boolean } | null>(null);
  const [query, setQuery] = useState("");
  const [mapLayer, setMapLayer] = useState<string | null>(null);
  const [mapFocus, setMapFocus] = useState<BenchSelection | null>(null);
  const [sheetOpen, setSheetOpen] = useState(false);
  const [sheetExpanded, setSheetExpanded] = useState(false);
  const [pinnedHeight, setPinnedHeight] = useState(0);
  const [chosenSetup, setChosenSetup] = useState<SavedLayout | null>(null);
  const layouts = (profile.layouts ?? []).filter((layout) => layout.platform === platform);
  const live = displays?.platform === platform ? displays.displays : [];
  const runSetup = live.length && !displays?.unavailable ? closestSetup(layouts, live) : null;
  const explicitSetup = chosenSetup && layouts.find((layout) => sameSavedSetup(layout, chosenSetup));
  const layout = explicitSetup || layouts[runSetup ?? 0];
  const adjust = () => props.onAdjust(layout ? layouts.indexOf(layout) : undefined);
  const selectedItem = profile.items.find(({ id }) => id === selected?.itemId);
  const editItem = profile.items.find(({ id }) => id === editingApp?.id);
  const editTarget = editItem?.targets[platform];
  const sheetVisible = props.compact && sheetOpen;
  const itemWindows = layout?.placements.filter(({ itemId }) => itemId === selectedItem?.id) ?? [];
  const placement = itemWindows.find(({ id }) => id === selected?.placementId) ?? itemWindows[0];
  const excluded = useExcludedApps(platform, profile.items);
  const [adding, setAdding] = useState<AddKind | null>(null);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [announcement, setAnnouncement] = useState("");
  const nameInput = useRef<HTMLInputElement>(null);
  const renameButton = useRef<HTMLButtonElement>(null);
  const launchButton = useRef<HTMLButtonElement>(null);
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
  const nameProblem = !name.trim() ? "Give the Bench a name." : duplicate ? `Another Bench is already called “${name.trim()}”. Choose another name.` : null;
  const mine = activation?.profileId === profile.id;
  const visibleRun = activation && (mine || isRunning(activation)) ? activation : null;
  const panelRun = visibleRun && needsRunPanel(visibleRun) ? visibleRun : null;
  const keys = workspacePaths(config?.leaders ?? [], profile.id);
  const blocked = !profile.items.some(({ id }) => !isOff(profile, id)) || running || busy || (save.state !== "saved" && save.state !== "saving") || !!props.damaged;
  const waitingRun = useRef<{ action: "onLaunch" | "onSwitch" | "onRearrange"; profile: Profile } | null>(null);
  const runNow = useEffectEvent((action: "onLaunch" | "onSwitch" | "onRearrange") => { if (!blocked) props[action](); });
  useEffect(() => {
    const waiting = waitingRun.current;
    if (!waiting) return;
    if (save.state !== "saving") {
      waitingRun.current = null;
      runNow(waiting.action);
    } else if (waiting.profile !== profile) {
      waitingRun.current = null;
      toast(`${profile.name} changed, so it didn't run. Choose ${RUN_NAMES[waiting.action]} again when you're ready.`, "info");
    }
  }, [save.state, profile, toast]);
  const run = (action: "onLaunch" | "onSwitch" | "onRearrange") => {
    if (save.state === "saving") waitingRun.current = { action, profile };
    else props[action]();
  };
  const runnable = enabledProfile(profile);
  const allOff = profile.items.length > 0 && !runnable.items.length;
  const { available, managed } = workspaceControls(platform, displays);
  const rearrange = canRearrange(runnable, platform, wayland);
  const runningSetup = runSetup === null ? [] : (runnable.layouts ?? []).filter((setup) => setup.platform === platform).slice(runSetup, runSetup + 1);
  const changesWorkspaceLayout = managed && benchWorkspaces({ ...runnable, layouts: runningSetup }, platform)
    .some((name) => benchWorkspaceLayout(runnable, name) !== "unchanged");
  const runBlocked = props.damaged ?? (allOff ? "Every item is off. Turn one on to run this Bench." : save.state === "waiting" ? `${save.problem} Fix that, then run the Bench.`
    : save.state === "failed" ? "Your changes aren't saved. Retry save or discard unsaved edits, then run the Bench."
    : save.state === "saving" ? "Saves your changes first, then runs the Bench." : null);
  const apps = runnable.items.some((item) => item.targets[platform].type === "app");
  const savedPlaces = layouts.some(({ placements }) => placements.some(({ itemId }) => runnable.items.some(({ id }) => id === itemId)));
  const windowsHint = !apps ? "Opens everything in order."
    : wayland && profile.waylandCommand ? "Opens everything in order, then runs your compositor command."
    : !wayland && savedPlaces ? "Opens everything in order, then puts each window in its saved place."
    : "Opens everything in order. Windows open wherever their apps put them.";
  const launchHint = runBlocked ?? (profile.items.length ? windowsHint : "Add something to open first.");
  const switchHint = runBlocked ?? (apps ? changesWorkspaceLayout ? "Opens only what isn't running, then sets the layout of this Bench's Workspaces." : "Opens only what isn't running. Open windows stay where they are." : "Runs only the items set to run again on Switch.");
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

  const editApp = (id: string, chooseApp = false) => {
    setEditingApp({ id, chooseApp });
  };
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
    if (document.activeElement instanceof HTMLElement && !document.activeElement.closest(".bench-settings")) {
      source.current = document.activeElement;
    }
    setMapFocus(null);
    setSelected(next);
    if (props.compact) setSheetOpen(true);
    focusDetailsHeading(() => detailsHeading.current);
  };
  const selectItem = (itemId: string, pointerAppClick = false) => {
    setMapLayer(null);
    if (props.compact && pointerAppClick) {
      setMapFocus(null);
      setSelected({ itemId });
    } else {
      revealDetails({ itemId });
    }
  };
  const openSettings = () => {
    source.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setMapFocus(null);
    setSelected(null);
    setSheetOpen(true);
    focusDetailsHeading(() => settingsHeading.current);
  };
  const closeDetails = () => {
    setMapFocus(null);
    setSelected(null);
    setSheetOpen(false);
    setSheetExpanded(false);
    requestAnimationFrame(() => (source.current?.isConnected ? source.current : orderHeading.current)?.focus({ preventScroll: true }));
  };
  const escapeBack = useEffectEvent((event: globalThis.KeyboardEvent) => {
    if (event.key !== "Escape" || event.defaultPrevented || renaming || (props.compact ? !sheetVisible : !selectedItem)) return;
    const focused = document.activeElement;
    if (focused && focused !== document.body) return;
    if (document.querySelector(OPEN_LAYER)) return;
    closeDetails();
  });
  const reorderSelected = useEffectEvent((event: globalThis.KeyboardEvent) => {
    const step = event.key === "ArrowUp" ? -1 : event.key === "ArrowDown" ? 1 : 0;
    if (!step || !event.altKey || event.ctrlKey || event.metaKey || event.shiftKey || event.defaultPrevented || !selectedItem || query.trim()) return;
    if (document.activeElement?.closest(USES_ARROWS) || document.querySelector(OPEN_LAYER)) return;
    event.preventDefault();
    const from = profile.items.indexOf(selectedItem);
    const to = from + step;
    if (to < 0 || to >= profile.items.length) return;
    props.onEdit((current) => reorderItems(current, moveItem(current.items, current.items.findIndex(({ id }) => id === selectedItem.id), to)));
    setAnnouncement(`${selectedItem.label} moved to position ${to + 1} of ${profile.items.length}.`);
    requestAnimationFrame(() => orderButtons.current.get(selectedItem.id)?.scrollIntoView?.({ block: "nearest" }));
  });
  useEffect(() => {
    const listen = (event: globalThis.KeyboardEvent) => {
      escapeBack(event);
      reorderSelected(event);
    };
    document.addEventListener("keydown", listen);
    return () => document.removeEventListener("keydown", listen);
  }, []);
  const showWindow = (placementId: string) => {
    const window = layout?.placements.find(({ id }) => id === placementId);
    if (!window) return;
    if (mapLayer !== null && savedWorkspace(window.desk) !== mapLayer) setMapLayer(null);
    setMapFocus({ itemId: window.itemId, placementId });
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
  const dragSource = (item: Action) => ({
    itemId: item.id, label: item.label, places: !wayland && item.targets[platform].type === "app" && !isExcludedItem(excluded, platform, item),
  });
  const { drag, start: startDrag } = useBenchDrag({
    items: profile.items,
    onReorder: (items) => {
      props.onChange(reorderItems(profile, items));
      const moved = items.findIndex((item, index) => item.id !== profile.items[index]?.id);
      setAnnouncement(`Opening order changed from position ${moved + 1}.`);
    },
    onPlace: (source, { displayId, rect, name }) => {
      const setup = layout ?? connectedSetup(platform, live);
      const own = setup.placements.filter(({ itemId }) => itemId === source.itemId);
      const moved = own.find(({ id }) => id === (source.placementId ?? selected?.placementId)) ?? own[0];
      const where = chooseSetupDisplay(setup, live, displayId, moved);
      saveLayout({ ...setup, placements: moved
        ? setup.placements.map((row) => row.id === moved.id ? { ...row, ...where, rect } : row)
        : [...setup.placements, { id: crypto.randomUUID(), itemId: source.itemId, title: "", ...where, rect }] });
      setAnnouncement(`${source.label} placed: ${name} of ${displayLabel(displayId, setup, live)}.`);
    },
  });
  const draggedItem = profile.items.find(({ id }) => id === drag?.source.itemId);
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
    props.onEdit((current) => removeProfileItem(current, item.id));
    const row = profile.items.findIndex(({ id }) => id === item.id);
    const next = profile.items[row + 1] ?? profile.items[row - 1];
    const target = next && orderButtons.current.get(next.id);
    if (selected?.itemId === item.id) {
      source.current = target ?? null;
      closeDetails();
    } else {
      requestAnimationFrame(() => (target ?? orderHeading.current)?.focus({ preventScroll: true }));
    }
    toast(`Removed ${item.label}`, "info", { label: "Undo", run: () => props.onEdit((current) => restoreProfileItem(current, profile, item)) });
  };

  const placed = wayland ? 0 : layout?.placements.filter(({ itemId }) => profile.items.some(({ id }) => id === itemId)).length ?? 0;
  const deleteReturn = useRef<HTMLElement | null>(null);
  const remove = () => {
    deleteReturn.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setSelected(null);
    setSheetOpen(false);
    setDeleting(true);
  };
  const keep = () => {
    setDeleting(false);
    requestAnimationFrame(() => (deleteReturn.current?.isConnected ? deleteReturn.current : renameButton.current)?.focus({ preventScroll: true }));
  };
  const order = (
      <BenchOrder key="order" heading={orderHeading} query={query} onQuery={setQuery}
        itemRef={(id, element) => { if (element) orderButtons.current.set(id, element); else orderButtons.current.delete(id); }} profile={profile} platform={platform} wayland={wayland} layout={layout} displays={displays} compact={props.compact}
        excluded={excluded} health={props.health} failed={(id) => props.failures.has(id)} selected={selected?.itemId} onSelect={selectItem} onEdit={editApp} onRemove={removeItem} onShowMap={showWindow}
        onReorder={(items) => props.onChange(reorderItems(profile, items))} order={drag?.order ?? null} dragging={drag?.source.from === "list" ? drag.source.itemId : undefined}
        onEnabled={(itemId, enabled) => props.onEdit((current) => setItemEnabled(current, itemId, enabled))}
        onDrag={(event, item) => startDrag(event, { ...dragSource(item), from: "list", reorders: !query.trim() && profile.items.length > 1 })} add={<AddMenu onChoose={setAdding} />}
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
      <BenchMap key="map" profile={profile} platform={platform} wayland={wayland} displays={displays} layouts={layouts} layout={layout} runSetup={runSetup} excluded={excluded} selected={mapFocus ?? (selectedItem ? { itemId: selectedItem.id, placementId: placement?.id } : null)} onSelect={revealDetails}
        drop={drag?.target ?? null} onDrag={(event, item, placementId) => startDrag(event, { ...dragSource(item), from: "map", reorders: false, placementId })} layer={mapLayer} onLayer={(next) => { setMapFocus(null); setMapLayer(next); }}
        windowRef={(id, element) => { if (element) mapButtons.current.set(id, element); else mapButtons.current.delete(id); }}
        onSetup={(index) => {
          setMapFocus(null);
          setChosenSetup(index === null ? null : layouts[index] ?? null);
          setSelected((before) => before && { itemId: before.itemId });
        }} onAdjust={adjust} onShowOrder={() => {
          orderHeading.current?.focus({ preventScroll: true });
          orderHeading.current?.scrollIntoView?.({ block: "start" });
        }} />
  );

  const details = (
      <aside className={`bench-settings${props.compact ? " bench-sheet" : ""}${sheetExpanded ? " expanded" : ""}`}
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
          {selectedItem ? <><button type="button" className="btn sm ghost" aria-label={`Back to Bench settings for ${profile.name}`} onClick={closeDetails}><Icon name="back" />Bench settings</button></>
            : <p className="bench-eyebrow">Bench settings</p>}
        </div>}
        {selectedItem ? <BenchDetails key={selectedItem.id} item={selectedItem} profile={profile} platform={platform} wayland={wayland} layout={layout} placement={placement}
          displays={displays} deskNames={props.deskNames ?? null} excluded={isExcludedItem(excluded, platform, selectedItem)} health={props.health(selectedItem)} failure={props.failures.get(selectedItem.id)} heading={detailsHeading}
          onChoose={(placementId) => { setMapFocus(null); setMapLayer(null); setSelected({ itemId: selectedItem.id, placementId }); }} onLayout={saveLayout}
          onTarget={(target, label) => setTarget(selectedItem, platform, target, label)} onName={(label) => updateItem({ ...selectedItem, label })}
          onEdit={(chooseApp) => editApp(selectedItem.id, chooseApp)}
          onEnabled={(enabled) => props.onEdit((current) => setItemEnabled(current, selectedItem.id, enabled))}
          onRerun={(enabled) => props.onChange(toggleProfileRerun(profile, selectedItem.id, enabled))}
          onRemove={() => removeItem(selectedItem)} onAdjust={adjust}
          orderFiltered={!!query.trim()}
          onMove={(to) => props.onEdit((current) => {
            const from = current.items.findIndex(({ id }) => id === selectedItem.id);
            return reorderItems(current, moveItem(current.items, from, to));
          })} />
        : <>
          <section aria-label="When it finishes">
            <h2 ref={settingsHeading} tabIndex={-1}>When it finishes</h2>
            <WorkspacePicker label="Landing Workspace" empty="Stay where you are" names={props.deskNames ?? null} value={profile.landingDesk}
              onChange={(landingDesk) => props.onChange({ ...profile, landingDesk })} />
            <p className="bench-help">{managed ? "After a launch or switch, Nimble shows this Workspace. Each window still goes to its own place."
              : available ? "Nimble isn't managing Workspaces now, so runs leave the Workspace as it is." : "Used where Nimble can manage Workspaces. It can't on this computer."}</p>
          </section>
          {available && (platform === "macos" || displays) && <WorkspaceLayouts profile={profile} platform={platform} onChange={(name, layout) => {
            props.onEdit((current) => withWorkspaceLayout(current, name, layout));
          }} />}
          <LeaderCutsSection profile={profile} onShowLeader={props.onShowLeader} />
          {!props.compact && <section className="row">
            <button type="button" className="btn sm" onClick={props.onDuplicate}><Icon name="copy" />Duplicate</button>
            <button type="button" className="btn sm danger" onClick={remove}><Icon name="trash" />Delete…</button>
          </section>}
        </>}
      </aside>
  );

  return (
    <PanelRow panel="benches-details" minRemaining={520} compact={props.compact} first={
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
            {thingsText(profile)}{placed > 0 && ` · ${plural(placed, "window")} placed`} · <BenchSaveStatus save={save} />
          </p>
        </div>
      </div>
      <div className="wi-actions" role="group" aria-label="Run this Bench">
        <button ref={launchButton} type="button" className="btn ink" disabled={blocked || !profile.items.length} {...hintOn("launch")} title={launchHint} aria-description={launchHint} onClick={() => run("onLaunch")}>
          <Icon name="launch" />
          Launch
        </button>
        <button type="button" className="btn" disabled={blocked || !profile.items.length} {...hintOn("switch")} title={switchHint} aria-description={switchHint} onClick={() => run("onSwitch")}>
          <Icon name="follow" />
          Switch
        </button>
        <button type="button" className="btn" disabled={blocked || !rearrange} {...hintOn("rearrange")} title={rearrangeHint} aria-description={rearrangeHint} onClick={() => run("onRearrange")}>
          <Icon name="tiles" />
          Rearrange
        </button>
        <Menu label={`More for ${profile.name}`} className="icon-btn" align="end" items={[
          { label: "Rename", icon: "edit", onSelect: startRename },
          ...(props.compact ? [{ label: "Bench settings", icon: "config" as const, onSelect: openSettings }] : []),
          { label: wayland ? "Compositor command…" : "Arrange windows…", icon: "tiles", onSelect: adjust },
          { label: "Recent runs", icon: "history", onSelect: () => setHistoryOpen(true) },
          { label: "Duplicate", icon: "copy", onSelect: props.onDuplicate },
          { label: "Delete…", icon: "trash", danger: true, separatorBefore: true, onSelect: remove },
        ]}><Icon name="more" /></Menu>
        {visibleRun && !panelRun && isRunning(visibleRun) && (
          <button type="button" className="btn bench-stop" disabled={busy || visibleRun.state === "cancelling"} title={`Stop ${visibleRun.profileName}`} onClick={props.onCancel}>Stop</button>
        )}
      </div>
      </header>
      {(props.runError || panelRun) && <div className="bench-run-area">
        {props.runError && <p className="notice bad bench-run-error" role="alert"><Icon name="warn" /><FileText text={props.runError} /></p>}
        {panelRun && <RunProgress key={panelRun.id} activation={panelRun} profile={mine ? profile : undefined}
          busy={busy} onCancel={props.onCancel} onDone={() => {
            props.onDoneRun();
            requestAnimationFrame(() => (launchButton.current?.disabled ? renameButton.current : launchButton.current)?.focus({ preventScroll: true }));
          }} onRecover={selectItem} />}
      </div>}
      </div>
      <div className="wi-scroll" inert={sheetVisible} aria-hidden={sheetVisible || undefined}>
      <p className="bench-hint">{hints[hinted]}{hinted === "launch" && !runBlocked && profile.items.length > 0 && managed && profile.landingDesk && <> You finish in <DeskTag name={profile.landingDesk} />.</>}</p>
      {props.damaged && <p className="notice bad" role="alert"><Icon name="warn" /><FileText text={props.damaged} /></p>}
      <BenchSaveRecovery save={save} onRetry={props.onRetrySave} onDiscard={props.onDiscardEdits} />
      {deleting && (
        <ConfirmBlock confirmLabel="Delete" onConfirm={props.onDelete} onKeep={keep}>
          Delete <b>{profile.name}</b>? {keys.length ? "Its Leader Cuts keys stop working. " : ""}This can't be undone.
        </ConfirmBlock>
      )}
      <div className="bench-board">
        {[arrangement, order]}
      </div>
      </div>
      <p className="visually-hidden" role="status">{announcement}</p>
      {drag && draggedItem && createPortal(
        <span className="bench-ghost" aria-hidden="true" style={{ left: drag.x, top: drag.y }}><BenchItemTile item={draggedItem} platform={platform} size={20} />{draggedItem.label}</span>, document.body)}
      {props.compact && details}
      {historyOpen && <Activity profileId={profile.id} profileName={profile.name} version={props.activityVersion} onClose={() => setHistoryOpen(false)} />}
      {editingApp && editItem && editTarget?.type === "app" && <EditAppDialog key={editItem.id}
        item={editItem} target={editTarget} platform={platform} startPicking={editingApp.chooseApp} onClose={() => setEditingApp(null)}
        onName={(label) => updateItem({ ...editItem, label })} onTarget={(target, label) => setTarget(editItem, platform, target, label)} />}
    </div>
    </section>
    } second={!props.compact && details} />
  );
}
