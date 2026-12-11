import { useId, useState } from "react";
import { Segmented, Switch } from "../app/controls";
import Dropdown from "../app/Dropdown";
import { Icon } from "../app/icons";
import { keyLabel } from "../app/keys";
import { useHost } from "../app/platform";
import EditScrolling from "./EditScrolling";
import { chordsFor, DEFAULT_CYCLE_LAYOUT, defaultCycleActive } from "./keyBindings";
import type { NotConnected } from "./map/remembered";
import type { Page } from "./page";
import { Card, PageHead, Pointer } from "./PageParts";
import { plateStyle } from "./presentation";
import LayoutPicker from "./LayoutPicker";
import { layoutsInCycle, ownPeek, saveScrolling, scrollingFor, scrollingSettings, setInCycle, type ScrollingSettings } from "./scrolling";
import { MAIN_AREAS, peekText, SIDE_PLACEMENTS } from "./scrollingText";
import { NumberField, type SetupProps } from "./SetupControls";
import SpacingCard from "./SpacingCard";
import { allDisplays, DEFAULT_ANIMATION_MS, hasOwnGaps, LAYOUT_CHOICES, MAX_ANIMATION_MS, ruleFor, type Easing, type TilingSettings } from "./tiling";
import { savedLayoutUsages } from "./zones/commit";
import { isPortrait } from "./zones/geometry";
import { HALVES, PRESETS, type ZoneLayout } from "./zones/presets";
import { layoutTitle } from "./zones/settings";
import ZoneThumbnail from "./zones/ZoneThumbnail";

const EVERY_WORKSPACE = "\u0000every";

const MAC_MODIFIERS = [{ value: "command", label: "Command" }, { value: "shift", label: "Shift" }, { value: "control", label: "Control" }, { value: "off", label: "Off" }] as const;
const DESKTOP_MODIFIERS = [{ value: "control", label: "Ctrl" }, { value: "shift", label: "Shift" }, { value: "off", label: "Off" }] as const;
const SAVED_ALT = { value: "alt", label: "Alt" } as const;

const STILL_WHEN = {
  macos: "while macOS is set to Reduce motion",
  windows: "while Animation effects is off in Windows",
  linux: "while animations are off in your desktop’s settings",
};

function DragKey({ tiling, macos, disabled, save }: { tiling: TilingSettings; macos: boolean; disabled: boolean; save: SetupProps["save"] }) {
  const desktopModifiers = tiling.desktopZoneDragModifier === "alt" ? [...DESKTOP_MODIFIERS, SAVED_ALT] : DESKTOP_MODIFIERS;
  const options = macos ? MAC_MODIFIERS : desktopModifiers;
  return (
    <div className="wp-row-field">
      <span>Hold while dragging</span>
      <Dropdown label="Hold while dragging" className="fit" disabled={disabled} options={[...options]}
        value={macos ? tiling.zoneDragModifier ?? "command" : tiling.desktopZoneDragModifier ?? "control"}
        onChange={(value) => {
          if (macos) {
            const modifier = MAC_MODIFIERS.find((option) => option.value === value)?.value;
            if (modifier) void save((current) => ({ ...current, zoneDragModifier: modifier }));
          } else {
            const modifier = desktopModifiers.find((option) => option.value === value)?.value;
            if (modifier) void save((current) => ({ ...current, desktopZoneDragModifier: modifier }));
          }
        }} />
      <small className="ws-muted">Drop a window on a highlighted zone to place it there.{macos ? "" : " Windows and Linux share this key; your Mac keeps its own."}</small>
    </div>
  );
}

function CycleChoices({ tiling, disabled, save }: { tiling: TilingSettings; disabled: boolean; save: SetupProps["save"] }) {
  const { platform } = useHost();
  const included = layoutsInCycle(tiling);
  const chord = chordsFor(tiling, { kind: "window", command: "cycle-layout" }, platform)[0] ?? (defaultCycleActive(tiling, platform) ? DEFAULT_CYCLE_LAYOUT : undefined);
  return (
    <fieldset className="wp-cycle" disabled={disabled} aria-describedby={included.length === 1 ? "ws-cycle-last" : undefined}>
      <legend>Include when you cycle layouts{chord && <> <kbd className="kc xs">{keyLabel(chord, platform)}</kbd></>}</legend>
      {LAYOUT_CHOICES.map(({ value, title }) => {
        const on = included.includes(value);
        const last = on && included.length === 1;
        return <label key={value} className="wp-check">
          <input type="checkbox" checked={on} disabled={last} aria-describedby={last ? "ws-cycle-last" : undefined}
            onChange={(event) => {
              const include = event.currentTarget.checked;
              void save((current) => setInCycle(current, value, include));
            }} />{title}
        </label>;
      })}
      {included.length === 1 && <small id="ws-cycle-last" className="ws-muted">One layout always stays in.</small>}
    </fieldset>
  );
}

export default function LayoutPage({ snapshot, disabled, save, saveStatus, away, onOpen, openZones, applyZoneLayout, deleteZoneLayout }: SetupProps & {
  away: NotConnected[];
  onOpen: (page: Page) => void;
  openZones: () => void;
  applyZoneLayout: (layout: ZoneLayout, workspace: string | null) => void;
  deleteZoneLayout: (layout: ZoneLayout) => void;
}) {
  const { platform } = useHost();
  const [editingScrolling, setEditingScrolling] = useState(false);
  const usageId = useId();
  const { status, workspaces } = snapshot;
  if (status.ownership === "unsupported") return (
    <div className="wp-page">
      <PageHead title="Layout and spacing" scope="Default for everything" saveStatus={saveStatus} />
      <Card id="ws-layout-unavailable" title="Window management isn’t available here">
        <p className="ws-muted">Layout, spacing, dragging and animation work only where Nimble manages windows. Layout settings are kept for computers where it does.</p>
      </Card>
    </div>
  );
  const macos = platform === "macos";
  const drags = macos || !!status.capabilities?.drag;
  const animates = macos || !!status.capabilities?.animation;
  const tiling = snapshot.tiling ?? {};
  const layout = tiling.layout ?? "tiles";
  const defaultZones = [...PRESETS, ...(tiling.zoneLayouts ?? [])].find(({ id }) => id === tiling.zoneLayout) ?? HALVES;
  const displays = allDisplays(status.displays, status.knownDisplays);
  const animation = tiling.animation ?? {};
  const animate = animation.retile ?? false;
  const setAnimation = (change: NonNullable<TilingSettings["animation"]>) =>
    void save((current) => ({ ...current, animation: { ...current.animation, ...change } }));
  const scrolling = scrollingSettings(tiling);
  const setScrolling = (change: Partial<ScrollingSettings>) => void save((current) => saveScrolling(current, change));
  const mainDisplay = status.displays.find((display) => display.primary) ?? status.displays[0];
  const ownAmounts = [...status.displays, ...away.filter((display) => display.scrolling)].flatMap((display) => {
    const known = displays.some(({ id }) => id === display.id) ? displays : [...displays, display];
    return ownPeek(tiling, display, known)
      ? [{ id: display.id, name: display.name, portrait: isPortrait(display), peek: scrollingFor(tiling, display, known).peek }] : [];
  });
  const rules = tiling.displays ?? [];
  const nameOf = (id: string) => displays.find((display) => display.id === id)?.name ?? id;
  const differing = [
    ...status.displays.flatMap((display) => {
      const rule = rules[ruleFor(rules, display, displays)];
      const own = [rule?.layout && layoutTitle(rule.layout), rule?.zoneLayout && "own zones", hasOwnGaps(tiling, display, displays) && "own gaps", ownAmounts.some(({ id }) => id === display.id) && "own side windows"].filter(Boolean).join(" · ");
      return own ? [<Pointer key={display.id} lead={<span className="nv-icon"><Icon name="display" /></span>} name={display.name} detail={own}
        onOpen={() => onOpen({ kind: "displays", display: display.id })} />] : [];
    }),
    ...away.filter((display) => display.layout || display.gaps || display.zones || display.scrolling).map((display) => (
      <Pointer key={display.id} lead={<span className="nv-icon"><Icon name="display" /></span>} name={display.name}
        detail={["Not connected", display.layout && "own layout", display.zones && "own zones", display.gaps && "own gaps", display.scrolling && "own side windows"].filter(Boolean).join(" · ")}
        onOpen={() => onOpen({ kind: "displays", display: display.id })} />
    )),
    ...workspaces.flatMap((row, index) => {
      const own = [
        row.layout && layoutTitle(row.layout),
        row.zoneLayout && "own zones",
        ...Object.entries(row.displayLayouts ?? {}).map(([id, settings]) => `${settings.layout ? layoutTitle(settings.layout) : "own zones"} on ${nameOf(id)}`),
      ].filter(Boolean).join(" · ");
      return own ? [<Pointer key={`workspace ${row.name}`} lead={<span className="ws-plate nv-plate" style={plateStyle(row.color, index)} aria-hidden="true">{index + 1}</span>}
        name={row.name} detail={own} onOpen={() => onOpen({ kind: "workspace", workspace: row.name, index })} />] : [];
    }),
  ];
  return (
    <div className="wp-page">
      <PageHead title="Layout and spacing" scope="Default for everything" saveStatus={saveStatus} sub="Used by every display and Workspace that doesn’t set its own." />
      <div className="wp-columns">
        <div className="wp-col">
          <Card id="ws-default-layout" title="Default layout">
            <LayoutPicker label="Default layout" value={layout} disabled={disabled} onZones={openZones}
              onChange={(next) => void save((current) => ({ ...current, layout: next }))} />
            <CycleChoices tiling={tiling} disabled={disabled} save={save} />
          </Card>
          <Card id="ws-default-scrolling" title="Scrolling">
            <div className="wp-zone-line">
              <span className="ws-layout-preview scrolling sc-thumb" aria-hidden="true"><i /><i /><i /></span>
              <span><strong>{peekText(scrolling.peek, isPortrait(mainDisplay))}</strong><small>{SIDE_PLACEMENTS.find(({ value }) => value === scrolling.sides)?.label} · {MAIN_AREAS.find(({ value }) => value === scrolling.zones)?.label}</small></span>
              <button type="button" className="btn sm" disabled={disabled || !mainDisplay} onClick={() => setEditingScrolling(true)}>Edit scrolling…</button>
            </div>
          </Card>
          <Card id="ws-default-zones" title="Zones">
            <div className="wp-zone-line">
              <ZoneThumbnail zones={defaultZones.zones} />
              <span><strong>{defaultZones.name}</strong><small>{layout === "zones" ? "Used by every display without its own zones" : "Used when a display or Workspace switches to Zones"}</small></span>
              <button type="button" className="btn sm" disabled={disabled} onClick={openZones}>Edit zones…</button>
            </div>
            {!!tiling.zoneLayouts?.length && <div className="zone-layout-saved">
              <h3>Your layouts</h3>
              <ul>{tiling.zoneLayouts.map((saved) => {
                const levels = savedLayoutUsages(saved.id, snapshot, displays);
                return <li key={saved.id}>
                  <ZoneThumbnail zones={saved.zones} />
                  <div><strong>{saved.name}</strong><small id={`${usageId}-${saved.id}`}>{levels.length ? `In use by ${levels.join(", ")}` : "Unused"}</small></div>
                  <Dropdown label={`Use ${saved.name} for`} className="sm" value="" placeholder="Use for…" disabled={disabled}
                    onChange={(choice) => applyZoneLayout(saved, choice === EVERY_WORKSPACE ? null : choice)}
                    options={[{ value: EVERY_WORKSPACE, label: "Every Workspace" }, ...workspaces.map(({ name }) => ({ value: name, label: name }))]} />
                  <button type="button" className="icon-btn" aria-label={`Delete ${saved.name}`} aria-describedby={levels.length ? `${usageId}-${saved.id}` : undefined}
                    title={levels.length ? undefined : "Delete"} disabled={disabled || levels.length > 0}
                    onClick={() => deleteZoneLayout(saved)}><Icon name="trash" /></button>
                </li>;
              })}</ul>
            </div>}
            {drags && <DragKey tiling={tiling} macos={macos} disabled={disabled} save={save} />}
          </Card>
        </div>
        <div className="wp-col">
          <SpacingCard snapshot={snapshot} disabled={disabled} save={save} />
          {animates ? <Card id="ws-animation" title="Animation">
            <div className="ws-toggle"><Switch label="Animate retiling" checked={animate} disabled={disabled}
              onChange={(on) => setAnimation({ retile: on })} /><span aria-hidden="true">Animate retiling</span></div>
            {animate && <div className="wp-field"><span aria-hidden="true">Duration</span>
              <NumberField label="Duration" hideLabel unit="ms" max={MAX_ANIMATION_MS} value={animation.duration ?? DEFAULT_ANIMATION_MS} disabled={disabled}
                onCommit={(value) => value !== null && setAnimation({ duration: value })} /></div>}
            <div className="ws-toggle"><Switch label="Animate scrolling" checked={scrolling.animate} disabled={disabled}
              onChange={(on) => setScrolling({ animate: on })} /><span aria-hidden="true">Animate scrolling</span></div>
            {scrolling.animate && <div className="wp-field"><span aria-hidden="true">Duration</span>
              <NumberField label="Scrolling duration" hideLabel unit="ms" max={MAX_ANIMATION_MS} value={scrolling.duration} disabled={disabled}
                onCommit={(value) => value !== null && setScrolling({ duration: value })} /></div>}
            {(animate || scrolling.animate) && <>
              <div className="wp-field"><span>Easing</span>
                <Segmented<Easing> label="Easing" size="sm" value={animation.easing ?? "ease-out"} onChange={(easing) => setAnimation({ easing })}
                  options={([["ease-out", "Ease out"], ["ease-in-out", "Ease in-out"], ["linear", "Linear"]] as const).map(([value, label]) => ({
                    value, label, disabled: disabled ? "Fix the configuration first." : undefined,
                  }))} /></div>
              <p className="ws-muted">Workspace switches don’t animate, and nothing animates {STILL_WHEN[platform]}.</p>
            </>}
          </Card> : !drags && <Card id="ws-drag-animation" title="Dragging and animation">
            <p className="ws-muted">Dragging tiled windows, dropping into zones and animation don’t work on this desktop. Layout settings are kept for computers where they do.</p>
          </Card>}
          <Card id="ws-differing" title="Displays and Workspaces with their own">
            {differing.length ? <ul className="wp-ptrs">{differing}</ul> : <p className="ws-muted">Every display and Workspace uses these defaults.</p>}
          </Card>
        </div>
      </div>
      {editingScrolling && mainDisplay && <EditScrolling tiling={tiling} displays={status.displays} known={displays} own={ownAmounts}
        animated={animates} disabled={disabled} save={save} onClose={() => setEditingScrolling(false)}
        onOpenDisplay={(display) => { setEditingScrolling(false); onOpen({ kind: "displays", display }); }} />}
    </div>
  );
}
