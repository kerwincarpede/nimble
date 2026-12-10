import { useEffect, useState, type CSSProperties } from "react";
import { Icon } from "../../app/icons";
import { finishZoneOverlay, zoneOverlayState, type ZoneOverlayResult, type ZoneOverlayState } from "./api";
import { zoneFrame, zoneGeometry, transpose } from "./geometry";
import { useHistory } from "./history";
import { PRESETS } from "./presets";
import StartFrom from "./StartFrom";
import { useZoneEdits } from "./useZoneEdits";
import ZoneCanvas from "./ZoneCanvas";
import ZoneSelection from "./ZoneSelection";
import { fromWindows, windowEdges } from "./referenceWindows";
import { spacedGaps } from "./spacing";
import "./zones.css";

function OverlayEditor({ state }: { state: ZoneOverlayState }) {
  const { input, workArea, availableArea } = state;
  const history = useHistory({ layout: input.layout, edited: input.edited });
  const { layout, edited } = history.value;
  const [tint, setTint] = useState(34);
  const [bottom, setBottom] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const portrait = workArea.height > workArea.width;
  const geometry = zoneGeometry({ id: input.display, name: "", workArea, availableArea }, spacedGaps(input.gaps, layout.spacing), workArea);
  const [snap, setSnap] = useState("");
  const edges = windowEdges(state.windows ?? [], geometry.area);
  const zones = portrait ? layout.zones.map(transpose) : layout.zones;
  const edits = useZoneEdits(zones, geometry, (next) => history.change(({ layout }) => ({
    layout: { ...layout, zones: portrait ? next.map(transpose) : next }, edited: true,
  })));
  const useWindows = () => {
    const next = fromWindows(state.windows ?? [], geometry.area, () => globalThis.crypto.randomUUID());
    if (next.length) {
      edits.clear();
      edits.commit(next);
    } else {
      edits.setMessage("There are no windows to use on this display.");
    }
  };
  const select = (id: string) => {
    const next = [...PRESETS, ...input.saved, input.layout].find((item) => item.id === id);
    if (next) {
      history.change(() => ({ layout: next, edited: false }));
      edits.clear();
    }
  };
  const finish = async (result: ZoneOverlayResult) => {
    if (saving) return;
    setSaving(true);
    setError("");
    try {
      await finishZoneOverlay(result);
    } catch (failure) {
      setError(String(failure));
      setSaving(false);
    }
  };
  useEffect(() => {
    const handler = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        void finish({ kind: "cancelled" });
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  });
  const focus = zones.find((zone) => edits.selected.includes(zone.id));
  const frame = focus && zoneFrame(focus, geometry);
  const panel = frame ? {
    "--zone-panel-x": `${(frame.x - workArea.x + frame.width / 2) * 100 / workArea.width}%`,
    "--zone-panel-y": `${(frame.y - availableArea.y + frame.height / 2) * 100 / Math.max(1, availableArea.height)}%`,
  } as CSSProperties : undefined;
  const safe = {
    top: Math.max(0, availableArea.y - workArea.y),
    bottom: Math.max(0, workArea.y + workArea.height - availableArea.y - availableArea.height),
  };
  return <main className="zone-overlay-editor" aria-label={input.title} onKeyDown={history.onKeyDown}
    style={{ "--zone-tint": `${tint}%` } as CSSProperties}>
    <ZoneCanvas overlay zones={zones} geometry={geometry} selected={edits.selected} onSelect={edits.select} onSelectMany={edits.selectMany} onMerge={edits.merge}
      onEdit={(next) => { edits.setMessage(""); edits.commit(next); }} onSplit={edits.split} onKeyEdit={edits.keyEdit}
      snapEdges={edges} onSnap={setSnap} />
    <div className="zone-overlay-safe" style={safe}>
    {focus && <aside className={`zone-overlay-hud${bottom ? " toolbar-bottom" : ""}`} aria-label="Selection" style={panel}>
      <ZoneSelection layout={layout} zones={zones} selected={edits.selected} edited={edited} geometry={geometry}
        onSplit={edits.split} onMerge={edits.merge} onRemove={edits.remove} onSize={edits.size} onOrder={edits.order}
        macos={state.windows !== null} compact />
      {edits.message && <p className="zone-message" role="status">{edits.message}</p>}
    </aside>}
    {(snap || (!focus && edits.message)) && <p className={`zone-overlay-snap${bottom ? " bottom" : ""}`} role="status">{snap || edits.message}</p>}
    <div className={`zone-overlay-toolbar${bottom ? " bottom" : ""}`} role="toolbar" aria-label="Zone editing">
      <strong className="zone-overlay-title"><Icon name="display" /><span>{input.title}</span></strong>
      <StartFrom current={layout.id} edited={edited} saved={input.saved} portrait={portrait} onChoose={select} compact />
      {state.windows !== null && <button type="button" className="btn zone-from-windows" onClick={useWindows}
        aria-label="From my windows" title="From my windows">
        <Icon name="tiles" /><span>From my windows</span>
      </button>}
      <div className="zone-history">
        <button type="button" className="icon-btn" aria-label="Undo" title="Undo" disabled={!history.canUndo} onClick={history.undo}><Icon name="undo" /></button>
        <button type="button" className="icon-btn" aria-label="Redo" title="Redo" disabled={!history.canRedo} onClick={history.redo}><Icon name="redo" /></button>
      </div>
      <label className="zone-overlay-tint"><span>Tint</span><input aria-label="Tint" type="range" min={7} max={75} value={tint}
        onChange={(event) => setTint(Number(event.currentTarget.value))} /></label>
      <button type="button" className="icon-btn zone-toolbar-flip" aria-label={bottom ? "Move toolbar to top" : "Move toolbar to bottom"}
        title={bottom ? "Move toolbar to top" : "Move toolbar to bottom"} onClick={() => setBottom(!bottom)}><Icon name="chev" /></button>
      <button type="button" className="btn ghost" disabled={saving} onClick={() => void finish({ kind: "cancelled" })}>Cancel</button>
      <button type="button" className="btn ink" disabled={saving} onClick={() => void finish({
        kind: "done", layoutId: layout.id, zones: edited ? layout.zones : null,
      })}>Done</button>
      {error && <span className="zone-message" role="alert">{error}</span>}
    </div>
    </div>
  </main>;
}

export default function ZoneOverlayWindow() {
  const [state, setState] = useState<ZoneOverlayState | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    let stopped = false;
    void zoneOverlayState().then((next) => { if (!stopped) setState(next); })
      .catch((failure: unknown) => { if (!stopped) setError(String(failure)); });
    return () => { stopped = true; };
  }, []);
  if (state) return <OverlayEditor state={state} />;
  return error ? <div className="zone-overlay-toolbar" role="alert">
    {error}<button type="button" className="btn" onClick={() => void finishZoneOverlay({ kind: "cancelled" }).catch(() => {})}>Cancel</button>
  </div> : null;
}
