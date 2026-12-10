import type { ReactNode } from "react";
import type { ManagementStatus, NamedWorkspace, WorkspaceLayout } from "../api";
import { displayState, plateStyle } from "../presentation";
import { BAR_PART_NAMES, guidance, type Selection } from "../selection";
import { allDisplays, setDisplayLayout, type TilingSettings } from "../tiling";
import { displayLayout } from "./layout";
import { BarControls, DisplayBarControls, FocusControls, NumbersControls, ReadingControls } from "./BarFocusPanes";
import DesktopSummary from "./DesktopSummary";
import DisplayGaps from "./DisplayGaps";
import { DisconnectedDisplays, NotConnectedPane } from "./NotConnected";
import LayoutPicker from "../LayoutPicker";
import { isPortrait } from "../zones/geometry";
import { resolveZones } from "../zones/settings";
import ZoneThumbnail from "../zones/ZoneThumbnail";
import type { NotConnected } from "./remembered";

export function PaneHeader({ title, selection, saveStatus, guide = guidance(selection) }: { title: string; selection: Selection; saveStatus?: ReactNode; guide?: string }) {
  return (
    <header className="ws-pane-head">
      <h2>{title}</h2>
      <p className="ws-guide">{guide}</p>
      {saveStatus}
    </header>
  );
}

export interface MapPaneProps {
  selection: Exclude<Selection, { kind: "workspace" } | { kind: "setup" }>;
  status: ManagementStatus;
  rows: NamedWorkspace[];
  tiling: TilingSettings | null;
  /** This system shows the Workspace bar, so the pane offers its controls. */
  macos: boolean;
  saveStatus: ReactNode;
  onSelect: (selection: Selection) => void;
  onCreate: (prefill?: { display?: string }) => void;
  barOn?: boolean;
  onBarChanged?: () => void;
  /** Saves the configuration; absent while saving is unavailable. */
  saveTiling?: (update: (settings: TilingSettings) => TilingSettings) => void;
  away?: NotConnected[];
  onForget?: (display: NotConnected) => void;
  openZones?: (display: string, onDisplay?: boolean) => void;
  wayland?: boolean;
}

export default function MapPane({ selection, status, rows, tiling, macos, saveStatus, onSelect, onCreate, barOn = true, onBarChanged = () => {}, saveTiling, away = [], onForget, openZones, wayland = false }: MapPaneProps) {
  const display = "display" in selection ? status.displays.find((screen) => screen.id === selection.display) : undefined;
  const known = allDisplays(status.displays, status.knownDisplays);
  const name = display?.name ?? "every display";
  const resolved = displayLayout(tiling, display, known);
  const editZones = display && openZones ? () => openZones(display.id) : undefined;
  const displayZones = resolveZones({ workspace: null, display: display?.id ?? null }, tiling, rows, known);
  const zoneButton = editZones && <div className="zone-layout-list">
    <div className="zone-layout-summary">
      <div><strong>{displayZones.zones.name}</strong><small>{displayZones.zoneSource?.display ? `Only ${name}` : "From the default"} · {displayZones.zones.zones.length} zones</small></div>
      <button type="button" className="btn" disabled={!saveTiling} onClick={editZones}>Edit zones…</button>
    </div>
    <ZoneThumbnail zones={displayZones.zones.zones} portrait={isPortrait(display)} large />
    <div className="zone-entry-buttons"><button type="button" className="btn" disabled={!saveTiling || wayland}
      title={wayland ? "Editing on the display isn’t available on Wayland." : undefined}
      onClick={() => display && openZones?.(display.id, true)}>Edit on {name}</button></div>
  </div>;
  const layoutPicker = <LayoutPicker label={`Layout on ${name}`} disabled={!display || !saveTiling} onZones={editZones}
    value={resolved.own ? resolved.layout : null} inherited={{ title: "Global default", layout: tiling?.layout ?? "tiles" }}
    onChange={(layout: WorkspaceLayout | null) => display && saveTiling?.((settings) => setDisplayLayout(settings, display, known, layout))} />;
  const unplugged = selection.kind === "display" && !display && away.find((entry) => entry.id === selection.display);
  if (selection.kind === "disconnected" || (selection.kind === "display" && !display && !unplugged)) {
    return <>
      <PaneHeader title="Disconnected displays" selection={{ kind: "disconnected" }} />
      <DisconnectedDisplays displays={away} onSelect={onSelect} />
    </>;
  }
  switch (selection.kind) {
    case "desktop":
    case "guide":
      return <>
        <PaneHeader title={selection.kind === "guide" ? "Set up your Workspaces" : "Your desktop"} selection={selection} />
        <DesktopSummary status={status} rows={rows} away={away} macos={macos} onSelect={onSelect} onCreate={() => onCreate()} />
      </>;
    case "display": {
      if (unplugged) {
        const main = status.displays.find((screen) => screen.primary) ?? status.displays[0];
        return <>
          <PaneHeader title={unplugged.name} selection={selection} saveStatus={saveStatus}
            guide="Not connected. Nimble keeps these settings until you plug it in again or forget it." />
          <button type="button" className="btn ghost" onClick={() => onSelect({ kind: "disconnected" })}>All disconnected displays</button>
          {openZones && <button type="button" className="btn" disabled={!saveTiling} onClick={() => openZones(unplugged.id)}>Edit zones…</button>}
          <NotConnectedPane key={unplugged.id} display={unplugged} mainName={main?.name ?? "the main display"} onForget={onForget && (() => onForget(unplugged))} />
        </>;
      }
      const own = rows.map((row, index) => ({ row, index, state: displayState(row, status) }))
        .filter(({ state }) => state.display?.id === selection.display);
      return <>
        <PaneHeader title={display?.name ?? "Display"} selection={selection} saveStatus={saveStatus} />
        <section className="ws-card">
          <h3>Workspaces on {name}</h3>
          {!own.length && <p className="ws-muted">No Workspaces on this display.</p>}
          <ul className="map-shelf ws-pane-shelf" aria-label={`Workspaces on ${name}`}>
            {own.map(({ row, index }) => <li key={row.name}>
              <button type="button" className="map-part map-chip" onClick={() => onSelect({ kind: "workspace", workspace: row.name, index })}>
                <span className="ws-plate small" style={plateStyle(row.color, index)} aria-hidden="true">{index + 1}</span>{row.name}
              </button>
            </li>)}
            <li><button type="button" className="map-part map-chip map-add" onClick={() => onCreate({ display: selection.display })}>+ New Workspace</button></li>
          </ul>
        </section>
        <section className="ws-card" aria-labelledby="ws-display-layout">
          <h3 id="ws-display-layout">Default Layout</h3>
          {layoutPicker}
          {zoneButton}
          <p className="ws-muted">A Workspace’s own layout takes precedence. Select the windows on the map for gaps.</p>
        </section>
        {macos && (barOn
          ? <DisplayBarControls displayId={selection.display} onChanged={onBarChanged} />
          : <BarControls barOn={false} onChanged={onBarChanged} place={name} />)}
      </>;
    }
    case "bar":
    case "barPart":
      return <>
        <PaneHeader title={selection.kind === "bar" ? "Workspace bar" : BAR_PART_NAMES[selection.part]} selection={selection}
          saveStatus={selection.kind === "barPart" && selection.part === "numbers" ? undefined : saveStatus} />
        {selection.kind === "bar" && <BarControls barOn={barOn} onChanged={onBarChanged} place={name} displayId={selection.display} />}
        {selection.kind === "barPart" && selection.part === "numbers" && <NumbersControls onChanged={onBarChanged} />}
        {selection.kind === "barPart" && selection.part !== "numbers" && selection.display
          && <ReadingControls key={`${selection.display} ${selection.part}`} part={selection.part} displayId={selection.display} place={name} onChanged={onBarChanged} />}
      </>;
    case "focus":
      return <>
        <PaneHeader title="Focus highlight" selection={selection} />
        <FocusControls />
      </>;
    case "layout": {
      const own = rows.map((row, index) => ({ row, index })).filter(({ row }) =>
        displayState(row, status).display?.id === display?.id && (row.layout || row.zoneLayout || (display && row.displayLayouts?.[display.id])));
      return <>
        <PaneHeader title="Default Layout" selection={selection} saveStatus={saveStatus} />
        <section className="ws-card ws-layout-choice">
          <h3>{name}</h3>
          {layoutPicker}
          {zoneButton}
        </section>
        {!!own.length && <section className="ws-card">
          <h3>Workspaces with their own layout</h3>
          <ul className="ws-links">{own.map(({ row, index }) => <li key={row.name}>
            <button type="button" className="ws-link" onClick={() => onSelect({ kind: "workspace", workspace: row.name, index })}>{row.name}</button>
          </li>)}</ul>
        </section>}
        {display && <DisplayGaps display={display} displays={known} tiling={tiling} saveTiling={saveTiling} />}
      </>;
    }
  }
}
