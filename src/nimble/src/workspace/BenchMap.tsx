import { useEffect, useRef, useState, type CSSProperties, type PointerEvent } from "react";
import { createPortal } from "react-dom";
import Dialog from "../app/Dialog";
import Dropdown from "../app/Dropdown";
import FileText from "../app/FileText";
import { Icon } from "../app/icons";
import { useToast } from "../app/toast";
import { AppTile } from "../runtime/TargetFields";
import { workspaceName } from "../live-workspaces/keyBindings";
import type { Action, Platform } from "../runtime/types";
import { workspace, type Displays, type OpenWindows, type Placement, type Profile, type SavedLayout } from "./api";
import { displayGeometry, placementLabel, positionName, rectStyle, shortPosition, windowStacks, WINDOW_TITLE_HEIGHT } from "./benchMapGeometry";
import CaptureWindows from "./CaptureWindows";
import { ambiguousPlacements, connectedSetup, currentSetupMatches, layoutTopologyLabel, mergeCapturedWindows, previewWindows, savedWorkspace, setupGeometryLabel, showsItem } from "./layouts";
import { isOff, plural, targetSummary } from "./profile";
import { EXCLUDED_LABEL, isExcludedItem, type ExcludedApps } from "./rules";
import type { DropTarget } from "./useBenchDrag";
import { useWorkspaces } from "./useWorkspaces";

export interface BenchSelection {
  itemId: string;
  placementId?: string;
}

interface MapProps {
  profile: Profile;
  platform: Platform;
  wayland: boolean;
  displays: Displays | null;
  layouts: SavedLayout[];
  layout?: SavedLayout;
  runSetup: number | null;
  excluded: ExcludedApps;
  selected: BenchSelection | null;
  onSelect: (selection: BenchSelection) => void;
  onSetup: (layoutIndex: number | null) => void;
  onAdjust: () => void;
  onShowOrder: () => void;
  drop: DropTarget | null;
  onDrag: (event: PointerEvent<HTMLElement>, item: Action, placementId?: string) => void;
  layer: string | null;
  onLayer: (layer: string | null) => void;
  windowRef: (placementId: string, element: HTMLButtonElement | null) => void;
}

type Screen = ReturnType<typeof displayGeometry>["screens"][number];

interface SavedWindow {
  item: Action;
  placement: Placement;
  issue?: string;
  screenId?: string;
  preview: boolean;
  off: boolean;
}

function windowLabel({ item, placement }: SavedWindow) {
  return placement.title ? `${item.label} · ${placement.title}` : item.label;
}

function WindowDrawing({ platform, screen, windows, total, selected, drop, onDrag, onChoose, onStack, onAll, windowRef }: {
  platform: Platform;
  screen: Screen;
  windows: SavedWindow[];
  total: number;
  selected: string | undefined;
  drop: DropTarget | null;
  onDrag: MapProps["onDrag"];
  onChoose: (window: SavedWindow) => void;
  onStack: (title: string, windows: SavedWindow[]) => void;
  onAll: () => void;
  windowRef: MapProps["windowRef"];
}) {
  const screenRef = useRef<HTMLDivElement>(null);
  const [height, setHeight] = useState(0);
  useEffect(() => {
    const element = screenRef.current;
    if (!element) return;
    const measure = () => setHeight(element.clientHeight);
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  const byId = new Map(windows.map((window) => [window.placement.id, window]));
  const groups = windowStacks(windows.map((window) => window.placement), height);
  const crowded = total !== windows.length || groups.some(({ windows: spots, offset }) => spots.length > 1 || offset > 0);

  return (
    <figure className={`bench-display${screen.connected ? "" : " gone"}`} style={{ "--display-scale": screen.scale, "--display-ratio": screen.ratio } as CSSProperties}>
      <div ref={screenRef} className="bench-screen" role="group" aria-label={screen.name} data-drop-display={screen.connected ? screen.id : undefined} style={{ aspectRatio: screen.ratio }}>
        {drop?.displayId === screen.id && <span className="bench-drop" style={rectStyle(drop.rect)}><span>{drop.name}</span></span>}
        {groups.map(({ key, windows: spots, rect, offset }, index) => {
          const choices = spots.map((placement) => byId.get(placement.id)!);
          const active = choices.find(({ placement }) => placement.id === selected);
          const window = active ?? choices[choices.length - 1];
          const count = choices.length;
          const target = window.item.targets[platform];
          const where = `${positionName(rect)} · ${window.preview ? "Preview on " : ""}${screen.name}`;
          const label = count > 1 ? `${count} windows at ${where}` : [`${windowLabel(window)} window`, where, window.placement.desk && workspaceName(window.placement.desk), window.off && "Off", window.issue].filter(Boolean).join(", ");
          const covered = groups.slice(index + 1).some(({ rect: other }) => rect.x < other.x + other.width && other.x < rect.x + rect.width && rect.y < other.y + other.height && other.y < rect.y + rect.height);
          return (
            <button key={key} ref={(element) => spots.forEach(({ id }) => windowRef(id, element))} type="button"
              className={`bench-window${window.issue ? " warning" : ""}${window.off ? " off" : ""}${active ? " selected" : ""}${offset ? " under" : ""}${covered ? " covered" : ""}`}
              aria-label={label} title={label} aria-haspopup={count > 1 ? "dialog" : undefined}
              aria-pressed={count === 1 ? !!active : undefined}
              style={{ left: `calc(${rect.x}% + 3px)`, top: `calc(${rect.y}% + ${3 + offset}px)`, width: `calc(${rect.width}% - 6px)`, height: `calc(${rect.height}% - ${6 + offset}px)`, "--window-layer": index + 1 } as CSSProperties}
              onPointerDown={(event) => onDrag(event, window.item, window.placement.id)}
              onClick={() => count > 1 ? onStack(where, choices) : onChoose(window)}>
              <span className="bench-window-title" aria-hidden="true">
                <span className="bench-window-dots"><i /><i /><i /></span>
                <strong>{windowLabel(window)}</strong>
                {count > 1 && <span className="bench-window-count">{count}</span>}
              </span>
              <span className="bench-window-body" aria-hidden="true">
                <AppTile name={window.item.label} app={target.type === "app" ? target.app : undefined} size={22} />
                <small>{window.issue ?? (window.placement.desk ? `in ${workspaceName(window.placement.desk)}` : shortPosition(rect))}</small>
              </span>
            </button>
          );
        })}
        {!windows.length && <span className="bench-screen-empty">No windows saved here</span>}
      </div>
      <div className={`bench-stand ${screen.builtIn ? "laptop" : "monitor"}`} aria-hidden="true" />
      <figcaption>
        <span className="bench-display-name"><Icon name={screen.builtIn ? "laptop" : "display"} /><b title={screen.name}>{screen.name}</b></span>
        {!screen.connected && <span className="away">Not connected</span>}
        {crowded ? <button type="button" className="bench-link" aria-haspopup="dialog" aria-label={`Choose from all ${plural(total, "window")} on ${screen.name}`} onClick={onAll}>{plural(total, "window")}<Icon name="down" /></button>
          : screen.connected && screen.resolution && <span className="bench-resolution">{screen.resolution}</span>}
      </figcaption>
    </figure>
  );
}

export default function BenchMap({ profile, platform, wayland, displays, layouts, layout, runSetup, excluded, selected, onSelect, onSetup, onAdjust, onShowOrder, drop, onDrag, layer, onLayer, windowRef }: MapProps) {
  const { change } = useWorkspaces();
  const toast = useToast();
  const [picker, setPicker] = useState<{ title: string; items: BenchSelection[] } | null>(null);
  const [capture, setCapture] = useState<OpenWindows | null>(null);
  const [capturing, setCapturing] = useState(false);
  const [selectedWindows, setSelectedWindows] = useState<Set<string>>(new Set());
  const [assignments, setAssignments] = useState(false);
  const live = displays?.platform === platform ? displays.displays : [];
  const connected = live.map((display) => display.id);
  const runLayout = runSetup === null ? undefined : layouts[runSetup];
  const layoutUse = (setup: SavedLayout, index: number) => {
    if (index !== runSetup) return "Saved preview";
    return currentSetupMatches(setup, live) ? "Connected now" : "Closest setup for runs";
  };
  const apps = profile.items.filter((item) => item.targets[platform].type === "app");
  const byId = new Map(apps.map((item) => [item.id, item]));
  const ambiguous = layout ? ambiguousPlacements(profile, layout) : new Set<string>();
  const preview = layout && previewWindows(layout, live);
  const allWindows = (layout?.placements ?? []).flatMap((placement) => {
    const item = byId.get(placement.itemId);
    if (!item) return [];
    const issue = isExcludedItem(excluded, platform, item) ? EXCLUDED_LABEL : ambiguous.has(placement.id) ? "Needs a distinct window title" : undefined;
    const position = preview?.(placement);
    return [{ item, placement, issue, screenId: position?.id, preview: position?.fallback ?? false, off: isOff(profile, item.id) }];
  });
  const layers = [...new Set(allWindows.map(({ placement }) => savedWorkspace(placement.desk)))];
  const shownLayer = layer !== null && layers.includes(layer) ? layer : null;
  const windows = shownLayer === null ? allWindows : allWindows.filter(({ placement }) => savedWorkspace(placement.desk) === shownLayer);
  const shownSetup = layout ?? (live.length ? connectedSetup(platform, live) : null);
  const geometry = shownSetup ? displayGeometry(shownSetup, live) : null;
  const unsaved = apps.filter((item) => !allWindows.some(({ placement }) => placement.itemId === item.id));
  const setupLabels = layouts.map((setup) => layoutTopologyLabel(setup, live));
  const repeatedLabel = (index: number) => setupLabels.some((label, row) => row !== index && label === setupLabels[index]);
  const setupOptions = layouts.map((setup, index) => {
    const status = layoutUse(setup, index);
    return { value: String(index), label: setupLabels[index], detail: repeatedLabel(index) ? `${status} · ${setupGeometryLabel(setup)}` : status };
  });
  const runLabel = runSetup === null || !runLayout ? "" : repeatedLabel(runSetup)
    ? `${setupLabels[runSetup]} (${setupGeometryLabel(runLayout)})` : setupLabels[runSetup];
  const chooseSetup = layouts.length > 1 || (!!layout && !currentSetupMatches(layout, live));

  const pick = (selection: BenchSelection) => {
    const placement = allWindows.find((window) => window.placement.id === selection.placementId)?.placement;
    if (placement && shownLayer !== null && savedWorkspace(placement.desk) !== shownLayer) onLayer(null);
    onSelect(selection);
  };
  const choose = (window: SavedWindow) => pick({ itemId: window.item.id, placementId: window.placement.id });
  const chooseFrom = (title: string, choices: SavedWindow[]) => setPicker({
    title, items: choices.map(({ item, placement }) => ({ itemId: item.id, placementId: placement.id })),
  });

  const update = () => {
    if (capturing) return;
    setCapturing(true);
    workspace({ kind: "openWindows" })
      .then((result) => {
        if (!result.available) {
          toast(result.reason ?? "Nimble can't see the open windows here.", "warn");
          return;
        }
        setSelectedWindows(new Set(result.windows.filter((window) => !window.excluded && apps.some((item) => {
          const target = item.targets[platform];
          return target.type === "app" && showsItem(window, target);
        })).map((window) => window.id)));
        setAssignments(false);
        setCapture(result);
      })
      .catch((reason: unknown) => toast(String(reason), "warn"))
      .finally(() => setCapturing(false));
  };

  if (platform === "linux" && wayland) {
    return (
      <section className="bench-section bench-arrangement" aria-label="Windows">
        <h2 className="bench-section-title">Compositor command</h2>
        <p className="bench-help">Wayland limits window placement to your compositor. Nimble runs the command you provide and can report whether it ran.</p>
        {profile.waylandCommand && <code className="path">{targetSummary({ type: "command", command: profile.waylandCommand })}</code>}
        <div><button type="button" className="btn sm" onClick={onAdjust}><Icon name="edit" />{profile.waylandCommand ? "Change command…" : "Add a command…"}</button></div>
      </section>
    );
  }

  return (
    <section className="bench-section bench-arrangement" aria-label="Windows">
      <header className="bench-section-head">
        <div>
          <h2 className="bench-section-title">Window arrangement</h2>
          <p>{allWindows.length ? `${plural(allWindows.length, "window")} placed` : "Nothing has a saved place yet"}
            {unsaved.length > 0 && allWindows.length > 0 && ` · ${unsaved.length} without a place`}
          </p>
        </div>
        <div className="bench-section-actions">
          <button type="button" className="btn sm ghost" title="Save where your open windows are now" aria-disabled={capturing || undefined} aria-busy={capturing || undefined} onClick={update}>
            {capturing ? <><span className="spin" aria-hidden="true" />Looking at what's open…</> : <><Icon name="capture" />Update from what's open…</>}
          </button>
          <button type="button" className="btn sm ghost" onClick={onShowOrder}>Opening order <span aria-hidden="true">↓</span></button>
        </div>
      </header>
      <div className="bench-map-content">
        {(chooseSetup || layers.length > 1 || allWindows.some(({ placement }) => placement.desk)) && <div className="bench-map-options">
          {chooseSetup && <>
            <span>Display setup</span>
            <Dropdown label="Display setup" className="sm" value={layout ? String(layouts.indexOf(layout)) : ""} options={setupOptions} onChange={(value) => { onLayer(null); onSetup(Number(value)); }} />
            <button type="button" className="btn sm ghost" onClick={onAdjust}>Adjust…</button>
          </>}
          {layers.length > 1 && <>
            <span>Show</span>
            <Dropdown label="Window Workspace" className="sm" value={shownLayer === null ? "all" : String(layers.indexOf(shownLayer))} onChange={(value) => onLayer(value === "all" ? null : layers[Number(value)])}
              options={[{ value: "all", label: "All Workspaces" }, ...layers.map((desk, index) => ({ value: String(index), label: desk ? workspaceName(desk) : "No Workspace" }))]} />
          </>}
          {allWindows.some(({ placement }) => placement.desk) && <small>Workspace windows show their fallback positions.</small>}
        </div>}
        {displays?.unavailable && <p className="bench-help"><FileText text={displays.unavailable} /></p>}
        {layouts.length > 0 && connected.length > 0 && !displays?.unavailable && !runLayout &&
          <p className="bench-help">Multiple saved setups match these displays equally. Save a setup for the connected displays to use it in a run.</p>}
        {runLayout && layout !== runLayout && <p className="bench-help">Runs use {runLabel} with these displays connected.</p>}
        {geometry && (
          <div className="bench-map-board" role="group" aria-label="Display layout" style={{ "--display-span": geometry.span, "--display-gaps": geometry.screens.length - 1, "--window-title": `${WINDOW_TITLE_HEIGHT}px` } as CSSProperties}>
            {geometry.screens.map((screen) => {
              const saved = allWindows.filter(({ screenId }) => screenId === screen.id);
              return <WindowDrawing key={screen.id} platform={platform} screen={screen} windows={windows.filter(({ screenId }) => screenId === screen.id)} total={saved.length}
                selected={selected?.placementId} drop={drop} onDrag={onDrag} onChoose={choose} onStack={chooseFrom} onAll={() => chooseFrom(screen.name, saved)} windowRef={windowRef} />;
            })}
          </div>
        )}
        {apps.length > 0 && (unsaved.length > 0 ? <div className="bench-loose" role="group" aria-label="Apps without a saved place">
          <span>Choose an app to give it a place, or drag it:</span>
          {unsaved.map((item) => {
            const target = item.targets[platform];
            return <button key={item.id} type="button" aria-label={`Place ${item.label}`} aria-pressed={selected?.itemId === item.id} onPointerDown={(event) => onDrag(event, item)} onClick={() => pick({ itemId: item.id })}>
              <AppTile name={item.label} app={target.type === "app" ? target.app : undefined} size={18} />{item.label}
            </button>;
          })}
        </div> : <p className="bench-loose">Drag a window to move its saved place.</p>)}
        {!apps.length && <p className="bench-help">No apps yet, so nothing to place. Add an app, or update from what's open to save the windows you have now.</p>}
        {allWindows.some(({ preview }) => preview) && <p className="bench-help">Windows with no preferred display in this setup are shown at preview positions.</p>}
        {geometry && !geometry.exact && <p className="bench-help">Disconnected displays are shown at an estimated size. Their saved positions are kept.</p>}
        {ambiguous.size > 0 && <p className="msg bad">Some same-app windows need distinct, non-empty titles. Their placements are saved but skipped when running this Bench.</p>}
      </div>
      {picker && createPortal(<Dialog title={picker.title} eyebrow="Choose a window" className="bench-picker-dialog" onClose={() => setPicker(null)}>
        <ul className="dlg-body bench-window-picker">
          {picker.items.map((choice) => {
            const item = byId.get(choice.itemId);
            if (!item) return null;
            const window = allWindows.find(({ placement }) => placement.id === choice.placementId);
            return <li key={choice.placementId ?? item.id}><button type="button" className="btn" onClick={() => { setPicker(null); pick(choice); }}>
              <AppTile name={item.label} app={item.targets[platform].type === "app" ? item.targets[platform].app : undefined} size={22} /><span><strong>{window ? windowLabel(window) : item.label}</strong>
                {layout && window && <small>{placementLabel(window.placement, layout, live)}{window.issue && ` · ${window.issue}`}</small>}</span>
            </button></li>;
          })}
        </ul>
      </Dialog>, document.body)}
      {capture && createPortal(<Dialog title="Update from what's open" eyebrow={profile.name} onClose={() => setCapture(null)} footer={
        <><button type="button" className="btn ghost" onClick={() => setCapture(null)}>Cancel</button>
          <button type="button" className="btn ink" disabled={!selectedWindows.size} onClick={() => {
            change((list) => list.map((current) => current.id === profile.id ? mergeCapturedWindows(current, capture, selectedWindows, platform, assignments) : current));
            setCapture(null);
            onSetup(null);
          }}>Save chosen windows</button></>
      }><div className="dlg-body"><CaptureWindows open={capture} chosen={selectedWindows} onChoose={setSelectedWindows} assignments={assignments} onAssignments={setAssignments} /></div></Dialog>, document.body)}
    </section>
  );
}
