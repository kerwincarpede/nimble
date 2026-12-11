import { useRef, useState } from "react";
import { workspaceName } from "../live-workspaces/keyBindings";
import { Icon } from "../app/icons";
import { useOpenAppRules } from "../app/openAppRules";
import { runsCompositorCommand, useHost } from "../app/platform";
import { AppTile, CommandFields } from "../runtime/TargetFields";
import type { Platform } from "../runtime/types";
import type { Displays, Placement, Profile, SavedLayout } from "./api";
import {
  ambiguousPlacements,
  appItemsForPlatform,
  canvasDisplays,
  chooseSetupDisplay,
  closestSetup,
  connectedSetup,
  currentSetupMatches,
  layoutTopologyLabel,
  previewWindows,
  sameSavedSetup,
  setupGeometryLabel,
} from "./layouts";
import { PlacementDestination, WorkspacePicker } from "./Destinations";
import { ExactPosition, PlacementPresets } from "./PlacementFields";
import { plural } from "./profile";
import { EXCLUDED_LABEL, isExcludedItem, useExcludedApps, type ExcludedApps } from "./rules";

function joinNames(names: string[]): string {
  if (names.length <= 1) return names[0] ?? "";
  if (names.length === 2) return `${names[0]} and ${names[1]}`;
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

interface CanvasProps {
  profile: Profile;
  layout: SavedLayout;
  live: Displays | null;
  platform: Platform;
  excluded?: ExcludedApps;
  selected?: string | null;
  onSelect?: (placementId: string) => void;
  onDisplay?: (displayId: string) => void;
  mini?: boolean;
}

export function Canvas({ profile, layout, live, platform, excluded: excludedApps = new Set(), selected, onSelect, onDisplay, mini }: CanvasProps) {
  const connected = live?.platform === platform ? live.displays : [];
  const displays = canvasDisplays(layout, connected);
  const preview = previewWindows(layout, connected);
  return (
    <div className={`canvas${mini ? " mini" : ""}`} data-platform={platform} aria-label={mini ? undefined : "Display layout"} aria-hidden={mini || undefined}>
      {displays.map((display) => (
        <div key={display.id} className={`disp${display.connected ? "" : " away"}`} style={{ left: `${display.left}%`, top: `${display.top}%`, width: `${display.width}%`, height: `${display.height}%` }}>
          <div className="scr">
            <div className="sysbar" />
            <div className="wa">
              {(onDisplay || onSelect) && <button type="button" className="arrange-display-button" aria-label={`Move the window to ${display.name}`} disabled={!onDisplay} onClick={() => onDisplay?.(display.id)} />}
              {layout.placements.filter((placement) => preview(placement).id === display.id).map((placement) => {
                const item = profile.items.find(({ id }) => id === placement.itemId);
                if (!item) return null;
                const target = item.targets[platform];
                const appId = target.type === "app" ? target.app : undefined;
                const excluded = isExcludedItem(excludedApps, platform, item);
                const style = { left: `${placement.rect.x}%`, top: `${placement.rect.y}%`, width: `${placement.rect.width}%`, height: `${placement.rect.height}%` };
                const fallback = preview(placement).fallback;
                const suffix = [excluded ? EXCLUDED_LABEL : (placement.desk ? workspaceName(placement.desk) : "No Workspace"), fallback && "Preview"].filter(Boolean).join(" · ");
                const label = [`${item.label} window`, excluded && EXCLUDED_LABEL, fallback && `Preview on ${display.name}`].filter(Boolean).join(", ");
                const body = (
                  <>
                    <span className="wr-bar">{excluded ? <Icon name="exclude" /> : <><i /><i /><i /></>}{item.label}{!mini && ` · ${suffix}`}</span>
                    <span className="wr-body"><AppTile name={item.label} app={appId} size={mini ? 14 : 20} /></span>
                  </>
                );
                return onSelect ? (
                  <button key={placement.id} type="button" className={`wrect${excluded ? " ex" : ""}${placement.id === selected ? " sel" : ""}`} style={style} aria-label={label} aria-pressed={placement.id === selected} onClick={() => onSelect(placement.id)}>
                    {body}
                  </button>
                ) : (
                  <span key={placement.id} className={`wrect${excluded ? " ex" : ""}`} style={style}>{body}</span>
                );
              })}
            </div>
            <span className="dname">{display.name}</span>
          </div>
        </div>
      ))}
    </div>
  );
}

interface ArrangeProps {
  profile: Profile;
  displays: Displays | null;
  deskNames?: string[] | null;
  initialSetup?: number;
  onChange: (profile: Profile, options?: { quiet?: boolean }) => void;
}

export default function Arrange({ profile, displays, deskNames = null, initialSetup, onChange }: ArrangeProps) {
  const host = useHost();
  const { platform } = host;
  const [runsCommand] = useState(() => runsCompositorCommand(host, profile));
  const openAppRules = useOpenAppRules();
  const layouts = profile.layouts ?? [];
  const mine = layouts.map((layout, index) => ({ layout, index })).filter(({ layout }) => layout.platform === platform);
  const live = displays?.platform === platform ? displays.displays : [];
  const runSetup = live.length && !displays?.unavailable ? closestSetup(mine.map(({ layout }) => layout), live) : null;
  const [selectedSetup, setSetup] = useState(initialSetup);
  const setup = selectedSetup ?? runSetup ?? 0;
  const [selected, setSelected] = useState<string | null>(null);
  const [removingSetup, setRemovingSetup] = useState(false);
  const removeSetupButton = useRef<HTMLButtonElement>(null);
  const setupTabs = useRef<HTMLDivElement>(null);
  const appButtons = useRef(new Map<string, HTMLButtonElement>());
  const current = mine[Math.min(setup, mine.length - 1)] ?? null;
  const placement = current?.layout.placements.find(({ id }) => id === selected) ?? null;
  const apps = appItemsForPlatform(profile, platform);
  const excludedApps = useExcludedApps(platform, apps);
  const excludedPlaced = current
    ? apps.filter((app) => isExcludedItem(excludedApps, platform, app) && current.layout.placements.some((p) => p.itemId === app.id))
    : [];
  const selectedItem = placement ? profile.items.find(({ id }) => id === placement.itemId) ?? null : null;
  const selectedExcluded = !!selectedItem && isExcludedItem(excludedApps, platform, selectedItem);

  if (platform === "linux" && (runsCommand || runsCompositorCommand(host, profile))) {
    return (
      <>
        <div>
          <h3>Arrange windows</h3>
          <p className="sub">{host.wayland
            ? "Wayland doesn't let apps move other apps' windows. If your desktop has a command for it, such as swaymsg or hyprctl, Nimble runs it after opening everything."
            : "This Bench runs a compositor command after opening everything, so Nimble doesn't place its windows. Clear the command to arrange them here instead."}</p>
        </div>
        <div className="chip-note"><Icon name="info" /><span>Nimble can't check where windows end up on Wayland, so it reports the command as run, not as placed.</span></div>
        <div className="target-fields">
          <CommandFields
            command={profile.waylandCommand ?? { mode: "shell", script: "", cwd: null, env: [], timeoutMs: 60000, maxOutputBytes: 65536 }}
            onChange={(command) => onChange({ ...profile, waylandCommand: command.mode === "shell" && !command.script.trim() ? null : command }, { quiet: true })}
          />
        </div>
      </>
    );
  }

  const setLayout = (next: SavedLayout, quiet = false) => {
    if (!current) return;
    onChange({ ...profile, layouts: layouts.map((layout, index) => (index === current.index ? next : layout)) }, { quiet });
  };
  const useConnected = () => {
    if (!live.length) return;
    const connected = connectedSetup(platform, live);
    const existing = mine.findIndex(({ layout }) => sameSavedSetup(layout, connected));
    if (existing >= 0) {
      setSetup(existing);
      return;
    }
    onChange({ ...profile, layouts: [...layouts, connected] });
    setSetup(mine.length);
  };
  const pickApp = (itemId: string) => {
    if (!current) return;
    const existing = current.layout.placements.find((p) => p.itemId === itemId);
    if (existing) {
      setSelected(existing.id);
      return;
    }
    const displayId = current.layout.displays[0];
    const created: Placement = { id: crypto.randomUUID(), itemId, title: "", ...chooseSetupDisplay(current.layout, live, displayId), rect: { x: 0, y: 0, width: 50, height: 100 } };
    setLayout({ ...current.layout, placements: [...current.layout.placements, created] });
    setSelected(created.id);
  };
  const updatePlacement = (patch: Partial<Placement>, quiet = false) => {
    if (!current || !placement) return;
    setLayout({ ...current.layout, placements: current.layout.placements.map((p) => (p.id === placement.id ? { ...p, ...patch } : p)) }, quiet);
  };

  const chooseSetup = (index: number) => {
    setSetup(index);
    setSelected(null);
    setRemovingSetup(false);
  };
  const keepSetup = () => {
    setRemovingSetup(false);
    requestAnimationFrame(() => removeSetupButton.current?.focus({ preventScroll: true }));
  };
  const removeSetup = () => {
    if (!current) return;
    onChange({ ...profile, layouts: layouts.filter((_, index) => index !== current.index) });
    setSetup(0);
    setSelected(null);
    setRemovingSetup(false);
    requestAnimationFrame(() => (setupTabs.current?.querySelector<HTMLElement>('[role="tab"][tabindex="0"]') ?? setupTabs.current?.parentElement?.querySelector<HTMLElement>("button"))?.focus({ preventScroll: true }));
  };
  const setupLabels = mine.map(({ layout }) => layoutTopologyLabel(layout, live));
  const removePlacement = () => {
    if (!current || !placement) return;
    const { itemId } = placement;
    setLayout({ ...current.layout, placements: current.layout.placements.filter((p) => p.id !== placement.id) });
    setSelected(null);
    requestAnimationFrame(() => appButtons.current.get(itemId)?.focus({ preventScroll: true }));
  };

  return (
    <>
      <div>
        <h3>Arrange windows</h3>
        <p className="sub">Optional. Save where each app's window goes for a set of displays. When you launch, Nimble uses the setup that matches the displays you have connected.</p>
      </div>
      <p className="sub">While Nimble manages windows, they join their assigned Workspace’s layout. If the Workspace is unavailable, Nimble uses the saved display and position.</p>
      <WorkspacePicker label="Landing Workspace" empty="Stay where you are" names={deskNames} value={profile.landingDesk} onChange={(landingDesk) => onChange({ ...profile, landingDesk })} />
      {current && ambiguousPlacements(profile, current.layout).size > 0 && <p className="msg bad">Some same-app windows need distinct, non-empty titles. Their placements are saved but skipped when running this Bench.</p>}
      <div className="setups" ref={setupTabs}>
        {mine.length > 0 && <div className="setup-tabs" role="tablist" aria-label="Display setups" onKeyDown={(event) => {
          const shown = Math.min(setup, mine.length - 1);
          const next = { ArrowLeft: shown - 1, ArrowUp: shown - 1, ArrowRight: shown + 1, ArrowDown: shown + 1, Home: 0, End: mine.length - 1 }[event.key];
          if (next === undefined) return;
          event.preventDefault();
          const index = (next + mine.length) % mine.length;
          chooseSetup(index);
          event.currentTarget.querySelectorAll<HTMLElement>('[role="tab"]')[index]?.focus();
        }}>
          {mine.map(({ layout }, index) => (
            <button key={index} type="button" role="tab" className="tab" aria-selected={index === setup} tabIndex={index === Math.min(setup, mine.length - 1) ? 0 : -1} onClick={() => chooseSetup(index)}>
              {setupLabels[index]}
              <small>{index === runSetup ? (currentSetupMatches(layout, live) ? "connected now" : "used for runs") : plural(layout.displays.length, "display")}
                {setupLabels.some((label, row) => index !== row && setupLabels[index] === label) && ` · ${setupGeometryLabel(layout)}`}
              </small>
            </button>
          ))}
        </div>}
        <button type="button" className="btn sm" disabled={!live.length} onClick={useConnected}>
          <Icon name="plus" />
          Use connected displays
        </button>
      </div>
      {mine.length > 0 && live.length > 0 && !displays?.unavailable && runSetup === null && <p className="bench-help">Multiple saved setups match these displays equally. Save a setup for the connected displays to use it in a run.</p>}
      {displays?.unavailable && <div className="chip-note warn"><Icon name="warn" /><span>{displays.unavailable}</span></div>}
      {!current ? (
        <div className="chip-note"><Icon name="info" /><span>No display setups yet. Choose <b>Use connected displays</b> to start from the screens you have now, or skip this step and windows open wherever their apps put them.</span></div>
      ) : (
        <>
          <Canvas
            profile={profile}
            layout={current.layout}
            live={displays}
            platform={platform}
            excluded={excludedApps}
            selected={selected}
            onSelect={setSelected}
            onDisplay={placement && !selectedExcluded ? (displayId) => updatePlacement(chooseSetupDisplay(current.layout, live, displayId, placement)) : undefined}
          />
          {excludedPlaced.length > 0 && (
            <div className="notice warn" role="status">
              <Icon name="warn" />
              <span>
                <b>{joinNames(excludedPlaced.map((item) => item.label))} {excludedPlaced.length === 1 ? "is" : "are"} excluded.</b>{" "}
                Nimble opens {excludedPlaced.length === 1 ? "it" : "them"} but won't place {excludedPlaced.length === 1 ? "it" : "them"} here.{" "}
                {excludedPlaced.length === 1 ? "Its saved spot is" : "Their saved spots are"} kept.
                {openAppRules && <>{" "}<button type="button" className="link-btn" onClick={openAppRules}>Open App rules</button></>}
              </span>
            </div>
          )}
          <div className="arr-ctl">
            <div className="field">
              <span className="label">1 · Pick an app</span>
              <div className="place-apps">
                {apps.length ? apps.map((app) => {
                  const placed = current.layout.placements.find((p) => p.itemId === app.id);
                  const excluded = isExcludedItem(excludedApps, platform, app);
                  const target = app.targets[platform];
                  const on = !!placed && placed.id === selected;
                  const where = placed ? previewWindows(current.layout, live)(placed) : undefined;
                  return (
                    <button
                      key={app.id}
                      ref={(element) => { if (element) appButtons.current.set(app.id, element); else appButtons.current.delete(app.id); }}
                      type="button"
                      className={`place-app${excluded ? " excluded" : ""}`}
                      aria-pressed={on}
                      disabled={excluded && !placed}
                      title={excluded ? `${app.label}, ${EXCLUDED_LABEL}` : app.label}
                      onClick={() => pickApp(app.id)}
                    >
                      <AppTile name={app.label} app={target.type === "app" ? target.app : undefined} size={22} />
                      <span className="place-app-name">{app.label}</span>{" "}
                      <small>{excluded ? EXCLUDED_LABEL : where?.id ? `${where.fallback ? "Preview · " : ""}${layoutTopologyLabel({ ...current.layout, displays: [where.id] }, live)}` : "not placed"}</small>
                    </button>
                  );
                }) : <span className="faint">Add an app to place its window.</span>}
              </div>
            </div>
            <div className="field">
              <span className="label">2 · Choose where it goes</span>
              <PlacementPresets placement={placement} disabled={selectedExcluded} onChange={updatePlacement} />
              <p className="msg">{selectedExcluded ? `${EXCLUDED_LABEL}. Its saved spot is kept.` : placement ? "Click a display to move the window there." : "Pick an app first."}</p>
            </div>
          </div>
          {placement && !selectedExcluded && (
            <PlacementDestination placement={placement} layout={current.layout} displays={displays} names={deskNames} onChange={updatePlacement} onRemove={removePlacement} />
          )}
          {placement && <ExactPosition placement={placement} name={selectedItem?.label ?? "window"} disabled={selectedExcluded} onChange={updatePlacement}
            onRemove={removePlacement} />}
          {removingSetup ? (
            <div className="confirm" role="alert" onKeyDown={(event) => {
              if (event.key !== "Escape") return;
              event.preventDefault();
              event.stopPropagation();
              keepSetup();
            }}>
              <p>Remove the <b>{layoutTopologyLabel(current.layout, displays?.displays ?? [])}</b> setup{current.layout.placements.length > 0 && ` and its ${plural(current.layout.placements.length, "saved position")}`}? This can't be undone.</p>
              <button type="button" className="btn sm danger" onClick={removeSetup}>Remove</button>
              <button type="button" className="btn sm" autoFocus onClick={keepSetup}>Keep</button>
            </div>
          ) : (
            <div className="row">
              <button ref={removeSetupButton} type="button" className="link-btn" onClick={() => setRemovingSetup(true)}>
                Remove the {layoutTopologyLabel(current.layout, displays?.displays ?? [])} setup
              </button>
            </div>
          )}
        </>
      )}
    </>
  );
}

