import { useEffect, useId, useRef, useState, type CSSProperties } from "react";
import { createPortal } from "react-dom";
import Dialog from "../app/Dialog";
import FileText from "../app/FileText";
import { Icon } from "../app/icons";
import { useToast } from "../app/toast";
import { AppTile } from "../runtime/TargetFields";
import type { Action, Platform } from "../runtime/types";
import { workspace, type Displays, type OpenWindows, type Placement, type Profile, type SavedLayout } from "./api";
import { displayGeometry, placementLabel, positionName, rectStyle, windowStacks, WINDOW_TITLE_HEIGHT } from "./benchMapGeometry";
import CaptureWindows from "./CaptureWindows";
import { ambiguousPlacements, layoutTopologyLabel, mergeCapturedWindows, sameAppIdentity, sameTopology } from "./layouts";
import { plural, targetSummary } from "./profile";
import { EXCLUDED_LABEL, isExcludedItem, type ExcludedApps } from "./rules";
import { useWorkspaces } from "./useWorkspaces";
import "../live-workspaces/map/map.css";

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
  expanded: boolean | null;
  onExpand: (expanded: boolean) => void;
  layer: string | null;
  onLayer: (layer: string | null) => void;
  windowRef: (placementId: string, element: HTMLButtonElement | null) => void;
}

type Screen = ReturnType<typeof displayGeometry>["screens"][number];

interface SavedWindow {
  item: Action;
  placement: Placement;
  issue?: string;
}

function windowLabel({ item, placement }: SavedWindow) {
  return placement.title ? `${item.label} · ${placement.title}` : item.label;
}

function WindowDrawing({ screen, windows, selected, onChoose, onStack, windowRef }: {
  screen: Screen;
  windows: SavedWindow[];
  selected: string | undefined;
  onChoose: (window: SavedWindow) => void;
  onStack: (title: string, windows: SavedWindow[]) => void;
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

  return (
    <div className={`bench-monitor${screen.connected ? "" : " disconnected"}`} style={rectStyle(screen.bounds)}>
      <div className="map-bezel" />
      <div ref={screenRef} className="map-screen bench-monitor-screen" aria-label={screen.name}>
        {groups.map(({ key, windows: spots, rect, offset }, index) => {
          const choices = spots.map((placement) => byId.get(placement.id)!);
          const active = choices.find(({ placement }) => placement.id === selected);
          const window = active ?? choices[choices.length - 1];
          const count = choices.length;
          const where = `${positionName(rect)} · ${screen.name}`;
          const label = count > 1 ? `${count} windows at ${where}` : [`${windowLabel(window)} window`, where, window.placement.desk, window.issue].filter(Boolean).join(", ");
          const box = rectStyle(rect);
          return (
            <button key={key} ref={(element) => spots.forEach(({ id }) => windowRef(id, element))} type="button"
              className={`map-part map-window bench-window${window.issue ? " warning" : ""}${active ? " selected" : ""}`}
              aria-label={label} title={label} aria-haspopup={count > 1 ? "dialog" : undefined}
              aria-pressed={count === 1 ? !!active : undefined}
              style={{ ...box, top: `calc(${box.top} + ${offset}px)`, height: `calc(${box.height} - ${offset}px)`, "--window-layer": index + 1 } as CSSProperties}
              onClick={() => count > 1 ? onStack(where, choices) : onChoose(window)}>
              <span className="bench-window-title" aria-hidden="true">
                <span className="bench-window-dots"><i /><i /><i /></span>
                <strong>{windowLabel(window)}</strong>
                {count > 1 && <span className="bench-window-count">{count}</span>}
              </span>
              <span className="bench-window-body" aria-hidden="true"><AppTile name={window.item.label} size={18} />{window.placement.desk}</span>
            </button>
          );
        })}
        {!windows.length && <span className="map-empty">No windows saved here</span>}
      </div>
    </div>
  );
}

export default function BenchMap({ profile, platform, wayland, displays, layouts, layout, runSetup, excluded, selected, onSelect, onSetup, onAdjust, onShowOrder, expanded, onExpand, layer, onLayer, windowRef }: MapProps) {
  const { change } = useWorkspaces();
  const toast = useToast();
  const id = useId();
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
    return sameTopology(setup.displays, connected) ? "Connected now" : "Closest setup for runs";
  };
  const apps = profile.items.filter((item) => item.targets[platform].type === "app");
  const byId = new Map(apps.map((item) => [item.id, item]));
  const ambiguous = layout ? ambiguousPlacements(profile, layout) : new Set<string>();
  const allWindows = (layout?.placements ?? []).flatMap((placement) => {
    const item = byId.get(placement.itemId);
    if (!item) return [];
    const issue = isExcludedItem(excluded, platform, item) ? EXCLUDED_LABEL : ambiguous.has(placement.id) ? "Needs a distinct window title" : undefined;
    return [{ item, placement, issue }];
  });
  const layers = [...new Set(allWindows.map(({ placement }) => placement.desk ?? ""))];
  const shownLayer = layer !== null && layers.includes(layer) ? layer : null;
  const windows = shownLayer === null ? allWindows : allWindows.filter(({ placement }) => (placement.desk ?? "") === shownLayer);
  const geometry = layout ? displayGeometry(layout, live) : null;
  const unsaved = apps.filter((item) => !allWindows.some(({ placement }) => placement.itemId === item.id));
  const open = expanded ?? !!allWindows.length;

  const pick = (selection: BenchSelection) => {
    const placement = allWindows.find((window) => window.placement.id === selection.placementId)?.placement;
    if (placement && shownLayer !== null && (placement.desk ?? "") !== shownLayer) onLayer(null);
    onSelect(selection);
  };
  const choose = (window: SavedWindow) => pick({ itemId: window.item.id, placementId: window.placement.id });
  const chooseFrom = (title: string, choices: SavedWindow[]) => setPicker({
    title, items: choices.map(({ item, placement }) => ({ itemId: item.id, placementId: placement.id })),
  });

  const update = () => {
    setCapturing(true);
    workspace({ kind: "openWindows" })
      .then((result) => {
        if (!result.available) {
          toast(result.reason ?? "Nimble can't see the open windows here.", "warn");
          return;
        }
        setSelectedWindows(new Set(result.windows.filter((window) => !window.excluded && apps.some((item) => {
          const target = item.targets[platform];
          return target.type === "app" && sameAppIdentity(target.app, window.app);
        })).map((window) => window.id)));
        setAssignments(false);
        setCapture(result);
      })
      .catch((reason: unknown) => toast(String(reason), "warn"))
      .finally(() => setCapturing(false));
  };

  if (platform === "linux" && wayland) {
    return (
      <section className="wi-sec bench-arrangement" aria-label="Windows">
        <h2 className="bench-section-title">Compositor command</h2>
        <p className="sub">Wayland limits window placement to your compositor. Nimble runs the command you provide and can report whether it ran.</p>
        {profile.waylandCommand && <code className="path">{targetSummary({ type: "command", command: profile.waylandCommand })}</code>}
        <div><button type="button" className="btn sm" onClick={onAdjust}><Icon name="edit" />{profile.waylandCommand ? "Change command…" : "Add a command…"}</button></div>
      </section>
    );
  }

  return (
    <section className="wi-sec bench-arrangement" aria-label="Windows">
      <header className="wi-sec-head">
        <div>
          <h2 className="bench-section-title"><button type="button" className="bench-map-toggle" aria-expanded={open} aria-controls={id} onClick={() => onExpand(!open)}><Icon name={open ? "down" : "chev"} />Window arrangement</button></h2>
          <p className="sub"><span>{allWindows.length ? plural(allWindows.length, "saved window") : "No layout yet, so windows open wherever their apps put them."}</span>
            {unsaved.length > 0 && <> · <button type="button" className="link-btn" aria-haspopup="dialog" onClick={() => setPicker({ title: "Apps without a saved position", items: unsaved.map(({ id }) => ({ itemId: id })) })}>{unsaved.length} without a place</button></>}
          </p>
        </div>
        <div className="win-acts">
          <button type="button" className="btn sm ghost" disabled={capturing || (!layout && !profile.items.length)} onClick={update}><Icon name="capture" />{layout ? "Update from what's open" : "Capture from what's open"}</button>
          <button type="button" className="btn sm" onClick={onAdjust}>{layout ? "Adjust…" : "Arrange by hand…"}</button>
          {allWindows.length > 0 && <button type="button" className="btn sm ghost" onClick={onShowOrder}>Opening order <Icon name="down" /></button>}
        </div>
      </header>
      <div id={id} className="bench-map-content" hidden={!open}>
        {layouts.length > 0 && <div className="row bench-map-options">
          <label className="field">
            <span className="label">Display setup</span>
            <select value={layout ? layouts.indexOf(layout) : ""} onChange={(event) => { onLayer(null); onSetup(Number(event.target.value)); }}>
              {layouts.map((setup, index) => <option key={index} value={index}>{layoutTopologyLabel(setup, live)} · {layoutUse(setup, index)}</option>)}
            </select>
          </label>
          {layers.length > 1 && <label className="field">
            <span className="label">Window Workspace</span>
            <select value={shownLayer === null ? "" : layers.indexOf(shownLayer)} onChange={(event) => onLayer(event.target.value ? layers[Number(event.target.value)] : null)}>
              <option value="">All Workspaces</option>
              {layers.map((desk, index) => <option value={index} key={desk}>{desk || "No Workspace"}</option>)}
            </select>
          </label>}
        </div>}
        {displays?.unavailable && <p className="sub"><FileText text={displays.unavailable} /></p>}
        {layouts.length > 0 && connected.length > 0 && !displays?.unavailable && !runLayout &&
          <p className="sub">Multiple saved setups match these displays equally. Save a setup for the connected displays to use it in a run.</p>}
        {runLayout && layout !== runLayout && <p className="sub">Runs use {layoutTopologyLabel(runLayout, live)} with these displays connected.</p>}
        {geometry && layout && (
          <>
            <div className="map-board bench-map-board" aria-label="Display layout">
              <div className="bench-map-stage" style={{ "--setup-ratio": geometry.width / geometry.height, "--window-title": `${WINDOW_TITLE_HEIGHT}px` } as CSSProperties}>
                {geometry.screens.map((screen) => <WindowDrawing key={screen.id} screen={screen} windows={windows.filter(({ placement }) => placement.displayId === screen.id)} selected={selected?.placementId} onChoose={choose} onStack={chooseFrom} windowRef={windowRef} />)}
              </div>
            </div>
            <div className="bench-display-captions">
              {geometry.screens.map((screen) => {
                const saved = allWindows.filter(({ placement }) => placement.displayId === screen.id);
                return (
                  <div key={screen.id} className="map-name">
                    <strong>{screen.name}</strong>
                    {!screen.connected && <small>Disconnected</small>}
                    {saved.length > 0 && <button type="button" className="btn sm ghost" aria-haspopup="dialog" aria-label={`Choose from all ${plural(saved.length, "window")} on ${screen.name}`} onClick={() => chooseFrom(screen.name, saved)}>{plural(saved.length, "window")}<Icon name="down" /></button>}
                  </div>
                );
              })}
            </div>
            {!geometry.exact && <p className="sub">Disconnected displays are shown at an estimated size. Their saved positions are kept.</p>}
            {allWindows.some(({ placement }) => placement.desk) && <p className="sub">Windows assigned to a Workspace show their fallback positions.</p>}
            {ambiguous.size > 0 && <p className="msg bad">Some same-app windows need distinct, non-empty titles. Their placements are saved but skipped when running this Bench.</p>}
          </>
        )}
      </div>
      {picker && createPortal(<Dialog title={picker.title} eyebrow="Choose a window" onClose={() => setPicker(null)}>
        <ul className="dlg-body bench-window-picker">
          {picker.items.map((choice) => {
            const item = byId.get(choice.itemId);
            if (!item) return null;
            const window = allWindows.find(({ placement }) => placement.id === choice.placementId);
            return <li key={choice.placementId ?? item.id}><button type="button" className="btn" onClick={() => { setPicker(null); pick(choice); }}>
              <AppTile name={item.label} size={22} /><span><strong>{window ? windowLabel(window) : item.label}</strong>
                {layout && window && <small>{placementLabel(window.placement, layout, live)}{window.issue && ` · ${window.issue}`}</small>}</span>
            </button></li>;
          })}
        </ul>
      </Dialog>, document.body)}
      {capture && createPortal(<Dialog title="Update from what's open" onClose={() => setCapture(null)} footer={
        <><button type="button" className="btn ghost" onClick={() => setCapture(null)}>Cancel</button>
          <button type="button" className="btn" disabled={!selectedWindows.size} onClick={() => {
            change((list) => list.map((current) => current.id === profile.id ? mergeCapturedWindows(current, capture, selectedWindows, platform, assignments) : current));
            setCapture(null);
            onExpand(true);
            onSetup(null);
          }}>Save chosen windows</button></>
      }><div className="dlg-body"><CaptureWindows open={capture} chosen={selectedWindows} onChoose={setSelectedWindows} assignments={assignments} onAssignments={setAssignments} /></div></Dialog>, document.body)}
    </section>
  );
}
