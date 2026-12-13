import { useRef, useState } from "react";
import { Switch } from "../app/controls";
import Dropdown from "../app/Dropdown";
import { Grip, Icon } from "../app/icons";
import { useHost } from "../app/platform";
import type { BarDisplayStatus } from "../bar/api";
import BarPreview, { type BarNumbers } from "../bar/BarPreview";
import { arrangeWidgets, barLayouts, canMoveWidget, groupChoices, moveWidget, placeWidget, setWidgetEnabled, shownLayout } from "../bar/widgets";
import type { ManagementStatus, NamedWorkspace, WorkspaceLayout } from "./api";
import GapDiagram from "./GapDiagram";
import LayoutPicker from "./LayoutPicker";
import { displayLayout } from "./map/layout";
import { DISPLAY_BAR_ID, plural, type Page } from "./page";
import { Card } from "./PageParts";
import { displayState } from "./presentation";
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

export function DisplayBarCard({ display, bar, workspaces, flash, onOpen }: {
  display: { id: string; name: string };
  bar: BarSettings;
  workspaces: BarNumbers;
  flash: number;
  onOpen: (page: Page) => void;
}) {
  const { platform, wayland } = useHost();
  const drag = useRef<string | null>(null);
  const [over, setOver] = useState<string | null>(null);
  const settings = bar.status?.displays.find((entry) => entry.id === display.id);
  const glow = flash > 0 && <i key={flash} className="wp-flash" aria-hidden="true" />;
  if (bar.status && !bar.status.enabled) return (
    <Card id={DISPLAY_BAR_ID} title="Workspace bar" level={3}>
      {glow}
      <p className="ws-muted">Off on every display.</p>
      <div><button type="button" className="btn" onClick={() => onOpen({ kind: "bar" })}>Open Workspace bar</button></div>
    </Card>
  );
  if (!settings) return (
    <Card id={DISPLAY_BAR_ID} title="Workspace bar" level={3}>
      {glow}
      <p className="ws-muted">{bar.status ? "This display hasn’t reported its bar yet." : "Loading…"}</p>
    </Card>
  );
  const choices = arrangeWidgets(settings.widgets);
  const save = (change: Partial<Pick<BarDisplayStatus, "layout" | "widgets">>) => void bar.save({ display: { id: display.id, ...change } });
  return (
    <Card id={DISPLAY_BAR_ID} title="Workspace bar" level={3} className="wp-display-bar"
      tools={<Dropdown label={`Bar layout on ${display.name}`} className="fit" value={shownLayout(settings.layout)} options={barLayouts(platform, wayland)}
        onChange={(value) => {
          const layout = barLayouts(platform, wayland).find((entry) => entry.value === value)?.value;
          if (layout) save({ layout });
        }} />}>
      {glow}
      <div className="wp-look-pv">
        <BarPreview values={bar.look.values} notched={settings.notched} layout={settings.layout} size="strip" workspaces={workspaces}
          readings={choices.filter((choice) => choice.enabled).map((choice) => choice.id)} />
      </div>
      <ul className="wp-rds" aria-label={`Readings on ${display.name}`}>
        {groupChoices(choices).flatMap(({ choices: side }) => side.map(({ id, label, enabled }) => (
          <li key={id} className={`wp-rd${enabled ? "" : " off"}${over === id ? " drop" : ""}`} draggable={side.length > 1}
            onDragStart={(event) => {
              drag.current = id;
              event.dataTransfer.effectAllowed = "move";
              event.dataTransfer.setData("text/plain", id);
            }}
            onDragOver={(event) => {
              if (!drag.current || !side.some((choice) => choice.id === drag.current)) return;
              event.preventDefault();
              setOver(id);
            }}
            onDrop={(event) => {
              event.preventDefault();
              const from = drag.current;
              if (from && from !== id && side.some((choice) => choice.id === from)) save({ widgets: placeWidget(choices, from, id) });
              drag.current = null;
              setOver(null);
            }}
            onDragEnd={() => { drag.current = null; setOver(null); }}>
            <span className="ws-act-grip" aria-hidden="true">{side.length > 1 && <Grip />}</span>
            <span>{label}</span>
            <button type="button" className="icon-btn" disabled={!canMoveWidget(choices, id, -1)} aria-label={`Move ${label} earlier on ${display.name}`} title="Move earlier"
              onClick={() => save({ widgets: moveWidget(choices, id, -1) })}><Icon name="up" /></button>
            <button type="button" className="icon-btn" disabled={!canMoveWidget(choices, id, 1)} aria-label={`Move ${label} later on ${display.name}`} title="Move later"
              onClick={() => save({ widgets: moveWidget(choices, id, 1) })}><Icon name="down" /></button>
            <Switch label={`Show ${label} on ${display.name}`} checked={enabled}
              onChange={(next) => save({ widgets: setWidgetEnabled(choices, id, next) })} />
          </li>
        )))}
      </ul>
    </Card>
  );
}
