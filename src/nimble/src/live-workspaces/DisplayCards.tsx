import { Switch } from "../app/controls";
import { Icon } from "../app/icons";
import { useHost } from "../app/platform";
import { BarMiniature } from "./bar-page/BarMiniature";
import { CAPSULE_NAME, listed, placeText, themeText } from "./bar-page/words";
import type { ManagementStatus, NamedWorkspace, WorkspaceLayout } from "./api";
import GapDiagram from "./GapDiagram";
import LayoutPicker from "./LayoutPicker";
import { displayLayout } from "./map/layout";
import { DISPLAY_BAR_ID, plural, type Page } from "./page";
import { Card } from "./PageParts";
import { displayState } from "./presentation";
import { MAIN_SIDES, MAIN_SIZES, mainAndStackSettings, ownMainAndStack, setDisplayMainAndStack, type MainSide } from "./mainAndStack";
import { ownPeek, scrollingSettings, setDisplayPeek, MOST_SHOWN } from "./scrolling";
import { PEEK_SIDES, sideName } from "./scrollingText";
import { NumberField } from "./SetupControls";
import {
  clearDisplayGaps, effectiveGaps, gapsText, hasOwnGaps, ownValues, ruleFor, setDisplayGap, setDisplayLayout, type DisplayInfo, type TilingSettings,
} from "./tiling";
import type { BarSettings } from "./useBarSettings";
import { isPortrait } from "./zones/geometry";
import { layoutTitle, resolveZones } from "./zones/settings";
import ZoneThumbnail from "./zones/ZoneThumbnail";

type SaveTiling = (update: (settings: TilingSettings) => TilingSettings) => void;

export function DisplayLayoutCard({ display, known, rows, status, tiling, save, openZones, onOpen }: {
  display: DisplayInfo;
  known: DisplayInfo[];
  rows: NamedWorkspace[];
  status: ManagementStatus;
  tiling: TilingSettings | null;
  save?: SaveTiling;
  openZones: (startOnDisplay?: boolean) => void;
  onOpen: (page: Page) => void;
}) {
  const { wayland } = useHost();
  const resolved = displayLayout(tiling, display, known);
  const { zones, zoneSource } = resolveZones({ workspace: null, display: display.id }, tiling, rows, known);
  const peek = ownPeek(tiling, display, known);
  const shared = scrollingSettings(tiling).peek;
  const ownMain = ownMainAndStack(tiling, display, known);
  const sharedMain = mainAndStackSettings(tiling);
  const sharedSide = MAIN_SIDES.find(({ value }) => value === sharedMain.side)?.label ?? "Auto";
  const overriding = rows.map((row, index) => ({ row, index })).filter(({ row }) =>
    displayState(row, status).display?.id === display.id && (row.layout || row.displayLayouts?.[display.id]?.layout));
  return (
    <Card id="ws-display-layout" title="Layout" level={3} className="wp-display-layout wp-fill-layout">
      <LayoutPicker label={`Layout on ${display.name}`} compact disabled={!save} onZones={() => openZones()}
        value={resolved.own ? resolved.layout : null} inherited={{ title: "Use the default", layout: tiling?.layout ?? "tiles" }}
        onChange={(layout: WorkspaceLayout | null) => save?.((settings) => setDisplayLayout(settings, display, known, layout))} />
      {resolved.layout === "zones" && <div className="wp-zone-line">
        <ZoneThumbnail zones={zones.zones} portrait={isPortrait(display)} />
        <span><strong>{zones.name}</strong><small>{zoneSource?.display ? `Only ${display.name}` : "From the default"} · {plural(zones.zones.length, "zone")}</small></span>
        <button type="button" className="btn sm" disabled={!save} onClick={() => openZones()}>Edit zones…</button>
        <button type="button" className="btn sm" disabled={!save || wayland} aria-describedby={wayland ? "ws-edit-on-display" : undefined}
          onClick={() => openZones(true)}>Edit on {display.name}</button>
        {wayland && <small id="ws-edit-on-display" className="ws-muted">Editing on the display isn’t available on Wayland.</small>}
      </div>}
      {(resolved.layout === "scrolling" || peek) && <div className="wp-field" role="group" aria-labelledby="ws-display-sides">
        <span id="ws-display-sides">{resolved.layout === "scrolling" ? "Side windows" : "Side windows in Scrolling"}</span>
        <div className="ws-gap-row">
          {PEEK_SIDES.map((side) => {
            const name = sideName(side, isPortrait(display));
            return <NumberField key={side} label={name} accessibleName={`Shown ${name.toLowerCase()} on ${display.name}, percent`} unit="%" max={MOST_SHOWN} optional
              bold={peek?.[side] !== undefined} value={peek?.[side]} placeholder={shared[side]} disabled={!save}
              onCommit={(value) => save?.((settings) => setDisplayPeek(settings, display, known, side, value))} />;
          })}
        </div>
        <small className="ws-muted">How much of each shows. Grey numbers are the default.</small>
      </div>}
      {(resolved.layout === "main-and-stack" || ownMain.side !== undefined || ownMain.size !== undefined) && <div className="wp-field" role="group" aria-labelledby="ws-display-main">
        <span id="ws-display-main">{resolved.layout === "main-and-stack" ? "Main area" : "Main area in Main and stack"}</span>
        <div className="ws-gap-row">
          <span className={`ws-number${ownMain.side !== undefined ? " own" : ""}`}>
            <label htmlFor="ws-display-main-side">Side</label>
            <select id="ws-display-main-side" className="input" aria-label={`Main side on ${display.name}`} value={ownMain.side ?? ""} disabled={!save}
              onChange={(event) => {
                const side = (event.target.value || null) as MainSide | null;
                save?.((settings) => setDisplayMainAndStack(settings, display, known, "side", side));
              }}>
              <option value="">Default ({sharedSide})</option>
              {MAIN_SIDES.map(({ value, label }) => <option key={value} value={value}>{label}</option>)}
            </select>
          </span>
          <NumberField label="Size" accessibleName={`Main size on ${display.name}, percent`} unit="%" max={100} clamp={MAIN_SIZES} optional
            bold={ownMain.size !== undefined} value={ownMain.size} placeholder={sharedMain.size} disabled={!save}
            onCommit={(value) => save?.((settings) => setDisplayMainAndStack(settings, display, known, "size", value))} />
        </div>
        <small className="ws-muted">Where the main windows sit and how much they take. Grey is the default.</small>
      </div>}
      {overriding.length > 0 && <p className="wp-inherit"><Icon name="info" /><span>
        {overriding.map(({ row, index }, at) => {
          const own = resolveZones({ workspace: row.name, display: display.id }, tiling, rows, known).layout;
          return <span key={row.name}>{at > 0 && ", "}
            <button type="button" className="ws-link" onClick={() => onOpen({ kind: "workspace", workspace: row.name, index })}>{row.name}</button> uses {layoutTitle(own)}</span>;
        })} instead.
      </span></p>}
    </Card>
  );
}

export function DisplayGapsCard({ display, known, tiling, save }: {
  display: DisplayInfo;
  known: DisplayInfo[];
  tiling: TilingSettings | null;
  save?: SaveTiling;
}) {
  const settings = tiling ?? {};
  const own = hasOwnGaps(settings, display, known);
  const rules = settings.displays ?? [];
  const index = ruleFor(rules, display, known);
  const shared = effectiveGaps({ ...settings, displays: [] }, undefined, known);
  return (
    <Card id="ws-display-gaps" title="Gaps" level={3} tools={<div className="ws-toggle">
      <span aria-hidden="true">Own gaps</span>
      <Switch label={`Own gaps for ${display.name}`} checked={own} disabled={!save}
        onChange={(on) => save?.((current) => on
          ? setDisplayGap(current, display, known, "horizontal", effectiveGaps(current, display, known).horizontal)
          : clearDisplayGaps(current, display, known))} />
    </div>}>
      <GapDiagram name={display.name} label={`Gaps on ${display.name}, in points`} values={index >= 0 ? ownValues(rules[index]) : {}} shared={shared} disabled={!save}
        onCommit={(key, value) => save?.((current) => setDisplayGap(current, display, known, key, value))} />
      <p className="ws-muted">{own ? `In points. The default is ${gapsText(shared)}.` : "In points. Grey numbers are the default; type one to give this display its own."}</p>
    </Card>
  );
}

export function DisplayBarCard({ display, bar, flash, onOpen }: {
  display: { id: string; name: string };
  bar: BarSettings;
  flash: number;
  onOpen: (page: Page) => void;
}) {
  const status = bar.status;
  const settings = status?.displays.find((entry) => entry.id === display.id);
  const glow = flash > 0 && <i key={flash} className="wp-flash" aria-hidden="true" />;
  const open = <div className="wp-card-tools">
    <button type="button" className="btn" onClick={() => onOpen({ kind: "themes", display: display.id })}>Open Themes</button>
    <button type="button" className="btn" onClick={() => onOpen({ kind: "widgets", display: display.id })}>Open Widgets</button>
  </div>;
  if (status && !status.enabled) return (
    <Card id={DISPLAY_BAR_ID} title="Workspace bar" level={3}>
      {glow}
      <p className="ws-muted">Off on every display.</p>
      {open}
    </Card>
  );
  if (!status || !settings) return (
    <Card id={DISPLAY_BAR_ID} title="Workspace bar" level={3}>
      {glow}
      <p className="ws-muted">{status ? "This display hasn’t reported its bar yet." : "Loading…"}</p>
    </Card>
  );
  const many = status.displays.length > 1;
  const shows = settings.whatShows.filter((row) => row.enabled && status.capsules.includes(row.id)).map((row) => CAPSULE_NAME[row.id]);
  return (
    <Card id={DISPLAY_BAR_ID} title="Workspace bar" level={3} className="wp-display-bar">
      {glow}
      <div className="bp-summary">
        <span className="bp-thumb"><BarMiniature size={settings.size} bars={settings.bars} crop /></span>
        <p><b>{themeText(status)}</b>
          <small>{placeText(settings, many)}{settings.whatShowsDiffers ? " · its own widgets" : ""}</small></p>
      </div>
      <p className="ws-muted">{shows.length ? `Shows ${listed(shows)}.` : "Shows no widgets."}</p>
      {open}
    </Card>
  );
}
