import { savedLayoutUsages } from "./zones/commit";
import { HALVES, PRESETS, type ZoneLayout } from "./zones/presets";
import { Icon } from "../app/icons";
import ZoneThumbnail from "./zones/ZoneThumbnail";
import LayoutPicker from "./LayoutPicker";
import { keyLabel } from "../app/keys";
import { chordsFor, DEFAULT_CYCLE_LAYOUT, defaultCycleActive, type WindowCommand } from "./keyBindings";
import { useHost } from "../app/platform";
import { SHORT_RULE_NAMES } from "./ruleModel";
import { Switch } from "../app/controls";
import Dropdown from "../app/Dropdown";
import { ChoiceCards, NumberField, type SetupProps } from "./SetupControls";
import { allDisplays, DEFAULT_ACCORDION, DEFAULT_ANIMATION_MS, MAX_ANIMATION_MS, type Easing, type TilingSettings } from "./tiling";

const EVERY_WORKSPACE = "\u0000every";

export default function LayoutSetup({ snapshot, disabled, save, saveStatus, openSpacing, openAppRules, openWindowKeys, openZones, applyZoneLayout, deleteZoneLayout }: SetupProps & {
  openSpacing: () => void;
  openAppRules: () => void;
  openWindowKeys: () => void;
  openZones?: () => void;
  applyZoneLayout?: (layout: ZoneLayout, workspace: string | null) => void;
  deleteZoneLayout?: (layout: ZoneLayout) => void;
}) {
  const { platform } = useHost();
  const managed = snapshot.status.ownership !== "unsupported";
  if (!managed) {
    return (
      <>
        <header>
          <h2>Layout and spacing</h2>
        </header>
        <section className="ws-card" aria-labelledby="ws-layout-unavailable-title">
          <h3 id="ws-layout-unavailable-title">Window management isn’t available here</h3>
          <p className="ws-muted">Layout, spacing, dragging and animation work only where Nimble manages windows. Layout settings are kept for your Mac.</p>
        </section>
      </>
    );
  }
  const macos = platform === "macos";
  const tiling = snapshot.tiling ?? {};
  const layout = tiling.layout ?? "tiles";
  const defaultZones = [...PRESETS, ...(tiling.zoneLayouts ?? [])].find(({ id }) => id === tiling.zoneLayout) ?? HALVES;
  const displays = allDisplays(snapshot.status.displays, snapshot.status.knownDisplays);
  const key = (command: WindowCommand) => chordsFor(tiling, { kind: "window", command })[0];
  const toggleKey = key("toggle-layout");
  const cycleKey = key("cycle-layout") ?? (defaultCycleActive(tiling, platform) ? DEFAULT_CYCLE_LAYOUT : null);
  const floatKey = key("toggle-float");
  const previousKey = key("previous");
  const nextKey = key("next");
  const floats = tiling.float?.length ?? 0;
  const animation = tiling.animation ?? {};
  const animate = animation.retile ?? false;
  const setAnimation = (change: NonNullable<TilingSettings["animation"]>) =>
    void save((current) => ({ ...current, animation: { ...current.animation, ...change } }));
  return (
    <>
      <header>
        <h2>Layout and spacing</h2>
        {saveStatus}
      </header>
      <section className="ws-card" aria-labelledby="ws-layout-title">
        <h3 id="ws-layout-title">Default Layout</h3>
        <p className="ws-muted">Used unless a display or Workspace has its own layout.</p>
        <LayoutPicker label="Default Layout" value={layout} disabled={disabled} onZones={openZones}
          onChange={(next) => void save((current) => ({ ...current, layout: next }))} />
        {layout === "accordion" && <p className="ws-muted">
          Accordion offset · {tiling.accordionPadding ?? DEFAULT_ACCORDION} pt{" "}
          <button type="button" className="ws-link" onClick={openSpacing}>Edit in Spacing</button>
        </p>}
      </section>
      {openZones && <section className="ws-card zone-layout-list" aria-labelledby="ws-default-zones-title">
        <h3 id="ws-default-zones-title">Zones</h3>
        <div className="zone-layout-summary">
          <div><strong>{defaultZones.name}</strong><small>{layout === "zones" ? "Used by every display without its own zones" : "Used when a display or Workspace switches to Zones"}</small></div>
          <button type="button" className="btn" disabled={disabled} onClick={openZones}>Edit zones…</button>
        </div>
        <ZoneThumbnail zones={defaultZones.zones} large />
        {!!tiling.zoneLayouts?.length && <div className="zone-layout-saved">
          <h4>Your layouts</h4>
          <ul>{tiling.zoneLayouts.map((saved) => {
            const levels = savedLayoutUsages(saved.id, snapshot, displays);
            return <li key={saved.id}>
              <ZoneThumbnail zones={saved.zones} />
              <div><strong>{saved.name}</strong><small>{levels.length ? levels.join(" · ") : "Unused"}</small></div>
              {applyZoneLayout && <Dropdown label={`Use ${saved.name} for`} className="sm" value="" placeholder="Use for…" disabled={disabled}
                onChange={(choice) => applyZoneLayout(saved, choice === EVERY_WORKSPACE ? null : choice)}
                options={[{ value: EVERY_WORKSPACE, label: "Every Workspace" }, ...snapshot.workspaces.map(({ name }) => ({ value: name, label: name }))]} />}
              {deleteZoneLayout && <button type="button" className="icon-btn" aria-label={`Delete ${saved.name}`}
                title={levels.length ? `In use by ${levels.join(", ")}` : "Delete"} disabled={disabled || levels.length > 0}
                onClick={() => deleteZoneLayout(saved)}><Icon name="trash" /></button>}
            </li>;
          })}</ul>
        </div>}
      </section>}
      {macos && <section className="ws-card" aria-labelledby="ws-zone-drag-title">
        <h3 id="ws-zone-drag-title">Placing windows in zones</h3>
        <div className="ws-zone-drag-key">
          <span>Hold while dragging</span>
          <Dropdown label="Hold while dragging" className="fit" value={tiling.zoneDragModifier ?? "command"} disabled={disabled}
            onChange={(modifier) => {
              if (modifier === "off" || modifier === "command" || modifier === "shift" || modifier === "control") {
                void save((current) => ({ ...current, zoneDragModifier: modifier }));
              }
            }}
            options={[{ value: "command", label: "Command" }, { value: "shift", label: "Shift" }, { value: "control", label: "Control" }, { value: "off", label: "Off" }]} />
        </div>
        <p className="ws-muted">Drop on the highlighted zone to switch that Workspace to Zones. To change its layout again, click the current Workspace in the bar.</p>
      </section>}
      {!macos && snapshot.status.capabilities?.drag && <section className="ws-card" aria-labelledby="ws-zone-drag-title">
        <h3 id="ws-zone-drag-title">Placing windows in zones</h3>
        <div className="ws-zone-drag-key">
          <span>Hold while dragging</span>
          <Dropdown label="Hold while dragging" className="fit" value={tiling.desktopZoneDragModifier ?? "control"} disabled={disabled}
            onChange={(modifier) => {
              if (modifier === "off" || modifier === "control" || modifier === "shift" || modifier === "alt") {
                void save((current) => ({ ...current, desktopZoneDragModifier: modifier }));
              }
            }}
            options={[{ value: "control", label: "Ctrl" }, { value: "shift", label: "Shift" }, { value: "alt", label: "Alt" }, { value: "off", label: "Off" }]} />
        </div>
        <p className="ws-muted">Drop on the highlighted zone to switch that Workspace to Zones. Windows and Linux share this key; your Mac keeps its own.</p>
      </section>}
      <section className="ws-card" aria-labelledby="ws-layout-keys-title">
        <h3 id="ws-layout-keys-title">Using layouts</h3>
        <p>{macos
          ? "On macOS, drag a tiled window onto another window’s centre to swap them, or onto an edge to insert it there. In Accordion, click a window’s exposed edge to bring it forward."
          : "In Accordion, click a window’s exposed edge to bring it forward."}</p>
        <ul className="ws-links">
          {cycleKey && <li><kbd className="kc xs">{keyLabel(cycleKey, platform)}</kbd> Switch the active Workspace from Tiles to Accordion to Zones.</li>}
          <li>{toggleKey && <><kbd className="kc xs">{keyLabel(toggleKey, platform)}</kbd>{" "}</>}Switch the focused group between Tiles and Accordion without changing the saved default.</li>
          <li>{previousKey && <><kbd className="kc xs">{keyLabel(previousKey, platform)}</kbd>{" "}</>}Previous window · {nextKey && <><kbd className="kc xs">{keyLabel(nextKey, platform)}</kbd>{" "}</>}Next window. These work even when Accordion windows fully overlap.</li>
        </ul>
        <button type="button" className="btn" onClick={openWindowKeys}>Set window keys</button>
      </section>
      {macos ? <section className="ws-card" aria-labelledby="ws-animation-title">
        <h3 id="ws-animation-title">Animation</h3>
        <p className="ws-muted">Windows glide to their tiles when the layout changes. They never delay focus, keys or where windows end up, and Workspace switches don’t animate.</p>
        <div className="ws-toggle"><Switch label="Animate retiling" checked={animate} disabled={disabled}
          onChange={(on) => setAnimation({ retile: on })} /> <span aria-hidden="true">Animate retiling</span></div>
        {animate && <>
          <NumberField label="Duration" unit="ms" max={MAX_ANIMATION_MS} value={animation.duration ?? DEFAULT_ANIMATION_MS} disabled={disabled}
            onCommit={(value) => value !== null && setAnimation({ duration: value })} />
          <ChoiceCards<Easing> label="Easing" value={animation.easing ?? "ease-out"} disabled={disabled}
            onChange={(easing) => setAnimation({ easing })}
            options={[
              { value: "ease-out", title: "Ease out", text: "Quick to start, settling gently." },
              { value: "ease-in-out", title: "Ease in-out", text: "Gentle at both ends." },
              { value: "linear", title: "Linear", text: "A constant speed." },
            ]} />
          <p className="ws-muted">Windows that can’t keep up jump to their tiles, and nothing animates while macOS is set to Reduce motion.</p>
        </>}
      </section> : !snapshot.status.capabilities?.drag && <section className="ws-card" aria-labelledby="ws-drag-animation-title">
        <h3 id="ws-drag-animation-title">Dragging and animation</h3>
        <p className="ws-muted">Dragging tiled windows, dropping into zones and retiling animation work on macOS. Layout settings are kept for your Mac.</p>
      </section>}
      <section className="ws-card" aria-labelledby="ws-float-title">
        <h3 id="ws-float-title">Floating windows</h3>
        <p>A floating window stays in its Workspace, above the tiles, where you put it. It hides and returns with its Workspace like any other window.</p>
        <ul className="ws-links">
          {floatKey && <li><kbd className="kc xs">{keyLabel(floatKey, platform)}</kbd> floats or tiles the focused window</li>}
          <li><button type="button" className="ws-link" title="Open App rules" onClick={openAppRules}>
            {SHORT_RULE_NAMES.float} · {floats}
          </button></li>
          {snapshot.overlay && <li>{snapshot.overlay} follows focus instead</li>}
        </ul>
      </section>
    </>
  );
}
