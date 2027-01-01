import { useId, useLayoutEffect, useRef, useState, type MouseEvent, type ReactNode, type Ref, type RefObject } from "react";
import { workspaceName } from "../live-workspaces/keyBindings";
import { createPortal } from "react-dom";
import Dialog from "../app/Dialog";
import Disclosure from "../app/Disclosure";
import Dropdown from "../app/Dropdown";
import { Icon } from "../app/icons";
import { useOpenAppRules } from "../app/openAppRules";
import { Switch } from "../app/controls";
import { fileManager, hereName } from "../app/platform";
import { AppPicker, ArgumentsInput, AppTile, FolderInput, TargetFields } from "../runtime/TargetFields";
import { blankTarget, newShellCommand, takesArgs, takesFolder, type Action, type Platform, type Target } from "../runtime/types";
import type { Displays, Placement, Profile, RelativeRect, SavedLayout } from "./api";
import { pickedTarget, useInstalledApps } from "./apps";
import { BenchItemTile } from "./BenchOrder";
import { displayGeometry, placementLabel, positionName, rectStyle } from "./benchMapGeometry";
import { DisplayPreferences, WorkspacePicker } from "./Destinations";
import type { Health } from "./health";
import { ambiguousPlacements, chooseSetupDisplay, connectedSetup, folderName, LAYOUT_PRESETS, matchSetupDisplays, presetOf, previewWindows, savedWorkspace, workspaceControls } from "./layouts";
import { ExactPosition } from "./PlacementFields";
import { addKinds, appIdText, canRerunOnSwitch, isOff, KIND_NAMES, nth } from "./profile";
import { EXCLUDED_LABEL } from "./rules";

interface Props {
  item: Action;
  platform: Platform;
  wayland: boolean;
  profile: Profile;
  layout?: SavedLayout;
  placement?: Placement;
  displays: Displays | null;
  deskNames: string[] | null;
  excluded: boolean;
  health: Health;
  failure?: string;
  heading: Ref<HTMLHeadingElement>;
  onChoose: (placementId: string) => void;
  onLayout: (layout: SavedLayout, quiet?: boolean) => void;
  onTarget: (target: Target, label?: string) => void;
  onName: (label: string) => void;
  onEdit: (chooseApp?: boolean) => void;
  onRerun: (enabled: boolean) => void;
  onEnabled: (enabled: boolean) => void;
  onRemove: () => void;
  onAdjust: () => void;
  orderFiltered: boolean;
  onMove: (to: number) => void;
}

const COMMON_POSITIONS = LAYOUT_PRESETS.slice(0, 9);
const MORE_POSITIONS = LAYOUT_PRESETS.slice(9);

function Positions({ presets, rect, onChange }: { presets: typeof LAYOUT_PRESETS; rect?: RelativeRect; onChange: (rect: RelativeRect) => void }) {
  return presets.map((preset) => (
    <button key={preset.name} type="button" className="bench-preset" aria-label={preset.name} title={preset.name}
      aria-pressed={!!rect && presetOf(rect)?.name === preset.name} onClick={() => onChange(preset.rect)}>
      <span><i style={rectStyle(preset.rect)} /></span>
    </button>
  ));
}

function WindowPreview({ item, layout, placement, displays, excluded }: { item: Action; layout: SavedLayout; placement: Placement; displays: Displays | null; excluded: boolean }) {
  const live = displays?.platform === layout.platform ? displays.displays : [];
  const preview = previewWindows(layout, live);
  const where = preview(placement);
  const screen = displayGeometry(layout, live).screens.find(({ id }) => id === where.id);
  if (!screen) return null;
  const others = layout.placements.filter((other) => preview(other).id === screen.id && other.id !== placement.id && savedWorkspace(other.desk) === savedWorkspace(placement.desk));
  return (
    <div className="bench-mini">
      <div className="bench-mini-monitor" role="img" aria-label={`Saved window position: ${placementLabel(placement, layout, live)}`} style={{ aspectRatio: screen.ratio }}>
        {others.map((other) => <span key={other.id} style={rectStyle(other.rect)}><i className="other" /></span>)}
        <span style={rectStyle(placement.rect)}><i className={excluded ? "excluded" : "active"} /></span>
      </div>
      <p><b>{item.label}</b> · {where.fallback ? `Preview on ${screen.name}` : `${positionName(placement.rect)} of ${screen.name}`}
        {others.length > 0 && <small>Outlines are the other windows saved there{placement.desk ? ` in ${workspaceName(placement.desk)}` : ""}.</small>}</p>
    </div>
  );
}

function WindowSection({ item, platform, wayland, layout, placement, displays, deskNames, excluded, onChoose, onLayout, onAdjust }: Omit<Props, "heading">) {
  const ids = useId();
  const section = useRef<HTMLElement>(null);
  const openAppRules = useOpenAppRules();
  const live = displays?.platform === platform ? displays.displays : [];
  const setup = layout ?? connectedSetup(platform, live);
  const { managed } = workspaceControls(platform, displays);
  const matches = setup.placements.filter(({ itemId }) => itemId === item.id);
  const update = (patch: Partial<Placement>, quiet = false) => {
    if (placement) onLayout({ ...setup, placements: setup.placements.map((row) => row.id === placement.id ? { ...row, ...patch } : row) }, quiet);
  };
  const remove = () => {
    if (placement) onLayout({ ...setup, placements: setup.placements.filter((row) => row.id !== placement.id) });
  };
  const add = (patch: Partial<Placement>) => {
    const connected = [...matchSetupDisplays(setup, live)];
    const id = patch.preferredDisplays?.[0]?.id;
    const displayId = (id && (connected.find(([, display]) => display.id === id)?.[0]
      ?? setup.displays.find((saved) => saved === id)))
      || connected.find(([, display]) => display.primary)?.[0] || connected[0]?.[0] || setup.displays[0];
    if (!displayId) return;
    const entry = { id: crypto.randomUUID(), itemId: item.id, title: "", ...chooseSetupDisplay(setup, live, displayId),
      rect: LAYOUT_PRESETS[0].rect, ...patch };
    onLayout({ ...setup, placements: [...setup.placements, entry] });
    onChoose(entry.id);
  };
  const position = (rect: RelativeRect) => placement ? update({ rect }) : add({ rect });
  const extra = placement && MORE_POSITIONS.includes(presetOf(placement.rect) ?? LAYOUT_PRESETS[0]);

  let content: ReactNode;
  if (wayland) {
    content = <><p className="bench-help">Your compositor controls window positions on Wayland.</p>
      <div><button type="button" className="btn sm" onClick={onAdjust}>Compositor command…</button></div></>;
  } else if (!setup.displays.length) {
    content = <p className="bench-help">Nimble can't see a display to place this window on.</p>;
  } else {
    content = <>
      {placement && <WindowPreview item={item} layout={setup} placement={placement} displays={displays} excluded={excluded} />}
      {placement && matches.length > 1 && <div className="field">
        <label htmlFor={`${ids}-window`}>Window for {item.label}</label>
        <Dropdown id={`${ids}-window`} value={placement.id} onChange={onChoose}
          options={matches.map((other, index) => ({ value: other.id, label: other.title || `Window ${index + 1}`, detail: positionName(other.rect) }))} />
      </div>}
      {!excluded && <>
        <DisplayPreferences layout={setup} displays={displays} placement={placement}
          onChange={(preferredDisplays) => !preferredDisplays.length ? remove() : placement ? update({ preferredDisplays }) : add({ preferredDisplays })} />
        {placement && <>
          <WorkspacePicker label="Workspace" empty="None, use the position below" names={deskNames} value={placement.desk} onChange={(desk) => update({ desk })} />
          <p className="bench-help">{!managed ? "Nimble isn't managing Workspaces now, so the position below is used." : placement.desk ? `The window joins ${workspaceName(placement.desk)} and takes its place in that Workspace's layout.` : "Choose a Workspace to tile the window there instead."}</p>
        </>}
        <div className="field" role="group" aria-labelledby={`${ids}-position`}>
          <span className="label" id={`${ids}-position`}>{placement?.desk ? `If ${workspaceName(placement.desk)} isn't available` : "Position"}</span>
          <div className="bench-presets"><Positions presets={COMMON_POSITIONS} rect={placement?.rect} onChange={position} /></div>
          {!placement && <p className="bench-help">Choose a position to save one.</p>}
          <Disclosure key={`${placement?.id}-${extra}`} open={extra} title="More positions">
            <div className="bench-presets"><Positions presets={MORE_POSITIONS} rect={placement?.rect} onChange={position} /></div>
          </Disclosure>
        </div>
      </>}
      {placement && <ExactPosition key={placement.id} name={item.label} placement={placement} disabled={excluded} onChange={update} onRemove={() => {
        remove();
        requestAnimationFrame(() => section.current?.querySelector<HTMLElement>(".bench-preset")?.focus({ preventScroll: true }));
      }} />}
    </>;
  }
  return (
    <section ref={section} aria-label="Window position">
      <h3>Window</h3>
      {content}
      {excluded && <p className="bench-help">{EXCLUDED_LABEL}. Any saved position is kept. {openAppRules && <button type="button" className="link-btn" onClick={openAppRules}>Open App rules</button>}</p>}
    </section>
  );
}

function AppField({ item, platform, target, changeButton, onPick, onTarget }: {
  item: Action;
  platform: Platform;
  target: Extract<Target, { type: "app" }>;
  changeButton: Ref<HTMLButtonElement>;
  onPick: () => void;
  onTarget: (target: Target) => void;
}) {
  const ids = useId();
  const set = (patch: { folder?: string | null; args?: string[] }) => {
    const { folder, args } = { folder: target.folder, args: target.args, ...patch };
    onTarget({ type: "app", app: target.app, ...(folder ? { folder } : {}), ...(args?.length ? { args } : {}) });
  };
  return <>
    <div className="field">
      <span className="label">App</span>
      <div className="bench-app-row">
        <AppTile name={item.label} app={target.app} size={24} />
        <span><b>{item.label}</b><small className="mono" title={appIdText(target.app)}>{appIdText(target.app) || `No app chosen on ${hereName(platform)}`}</small></span>
        <button ref={changeButton} type="button" className="btn sm" aria-label={`Change the app for ${item.label}`} onClick={onPick}>Change…</button>
      </div>
    </div>
    {takesFolder(target.app) && <div className="field">
      <label htmlFor={`${ids}-folder`}>Open a folder (optional)</label>
      <FolderInput id={`${ids}-folder`} label="the folder to open" value={target.folder ?? ""} onChange={(folder) => set({ folder })} onClear={() => set({ folder: null })} />
      {target.folder && <p className="bench-help">Its window is the one with {folderName(target.folder) === "~" ? "your home folder’s name" : `“${folderName(target.folder)}”`} in the title.</p>}
    </div>}
    {takesArgs(target.app) && <div className="field">
      <label htmlFor={`${ids}-args`}>Arguments, one per line (optional)</label>
      <ArgumentsInput id={`${ids}-args`} className="mono" rows={3} value={target.args ?? []} onChange={(args) => set({ args })} />
      {platform === "macos" && <p className="bench-help">macOS passes these only when it starts the app.</p>}
    </div>}
  </>;
}

function OtherApp({ target, platform, onClose, onTarget }: {
  target: Target;
  platform: Platform;
  onClose: () => void;
  onTarget: (target: Target, name: string) => void;
}) {
  const installed = useInstalledApps() ?? [];
  return <AppPicker bare platform={platform} title="Choose an app" onClose={onClose}
    onPick={(name, app, args) => onTarget(pickedTarget(target, { app, args }, installed), name)} />;
}

export function EditAppDialog({ item, target, platform, startPicking, onClose, onName, onTarget }: {
  item: Action;
  target: Extract<Target, { type: "app" }>;
  platform: Platform;
  startPicking: boolean;
  onClose: () => void;
  onName: (label: string) => void;
  onTarget: (target: Target, label?: string) => void;
}) {
  const id = useId();
  const [picking, setPicking] = useState(startPicking);
  const changeButton = useRef<HTMLButtonElement>(null);
  const returning = useRef(false);
  const back = () => {
    returning.current = true;
    setPicking(false);
  };
  useLayoutEffect(() => {
    if (!picking && returning.current) {
      returning.current = false;
      changeButton.current?.focus();
    }
  }, [picking]);
  return createPortal(
    <Dialog title={picking ? "Choose an app" : "Edit app"} eyebrow={item.label || undefined}
      className={picking ? "bench-app-dialog" : "bench-edit-app-dialog"}
      onClose={picking ? back : onClose}
      footer={<button type="button" className="btn" onClick={picking ? back : onClose}>{picking ? "Back" : "Done"}</button>}>
      <div className="dlg-body">
        {picking ? <OtherApp target={target} platform={platform} onClose={back} onTarget={(next, name) => {
          onTarget(next, name);
          back();
        }} /> : <>
          <div className="field">
            <label htmlFor={id}>Name</label>
            <input id={id} data-autofocus type="text" value={item.label} autoComplete="off" aria-invalid={!item.label.trim()}
              aria-describedby={item.label.trim() ? undefined : `${id}-problem`} onChange={(event) => onName(event.target.value)} />
            {!item.label.trim() && <p className="msg bad" id={`${id}-problem`}>Give it a name.</p>}
          </div>
          <AppField item={item} platform={platform} target={target} changeButton={changeButton} onPick={() => setPicking(true)} onTarget={onTarget} />
        </>}
      </div>
    </Dialog>, document.body);
}

export default function BenchDetails({ heading, ...props }: Props) {
  const { item, platform, profile, placement, health, failure } = props;
  const id = useId();
  const [picking, setPicking] = useState(false);
  const target = item.targets[platform];
  const app = target.type === "app";
  const reruns = profile.rerunOnSwitch?.includes(item.id) ?? false;
  const index = profile.items.findIndex(({ id }) => id === item.id);
  const last = profile.items.length - 1;
  const off = isOff(profile, item.id);
  const titleProblem = props.layout && placement && ambiguousPlacements(profile, props.layout).has(placement.id);
  const later = useRef<HTMLButtonElement>(null);
  const earlier = useRef<HTMLButtonElement>(null);
  const toFirst = useRef<HTMLButtonElement>(null);
  const toLast = useRef<HTMLButtonElement>(null);
  const move = (to: number, end: RefObject<HTMLButtonElement | null>, other: RefObject<HTMLButtonElement | null>) => {
    props.onMove(to);
    if (to === 0 || to === last) requestAnimationFrame(() => (end.current?.disabled ? other : end).current?.focus({ preventScroll: true }));
  };
  const pick = (event: MouseEvent<HTMLButtonElement>) => {
    event.currentTarget.focus();
    setPicking(true);
  };
  return (
    <>
      <header className="bench-item-head">
        <BenchItemTile item={item} platform={platform} size={38} />
        <div>
          <div className="bench-item-title">
            <h2 ref={heading} tabIndex={-1}>{item.label}</h2>
            {app && <button type="button" className="icon-btn bench-edit-app" aria-label={`Edit ${item.label}`} title="Edit app" aria-haspopup="dialog" onClick={(event) => {
              event.currentTarget.focus({ preventScroll: true });
              props.onEdit();
            }}><Icon name="edit" /></button>}
          </div>
          <p>{KIND_NAMES[target.type]} · opens {nth(index + 1)} of {profile.items.length}</p>
        </div>
        <Switch label={`Include ${item.label} when this Bench runs`} checked={!off} onChange={props.onEnabled} />
      </header>
      {titleProblem && <p className="notice warn"><Icon name="warn" />Give each window of this app a distinct title to place it.</p>}
      {health.kind !== "ok" && !off && <div className={`notice ${health.kind === "off" ? "" : "warn"}`}><Icon name={health.kind === "off" ? "info" : "warn"} /><div>
        {health.text}. Nimble skips this item here.
        {health.kind === "missing" && app && <p><button type="button" className="btn sm" onClick={(event) => {
          event.currentTarget.focus({ preventScroll: true });
          props.onEdit(true);
        }}>Choose another app</button></p>}
      </div></div>}
      {failure && <div className="notice bad"><Icon name="warn" /><div><b>Failed last run.</b> {failure}
        <p>{reruns ? "Fix it, then Switch to run it again without reopening the rest." : "Fix it, then Launch the Bench again."}</p></div></div>}
      {app && <WindowSection {...props} />}
      {!app && <section aria-label="Item target">
        <div className="field">
          <label htmlFor={id}>Name</label>
          <input id={id} type="text" value={item.label} autoComplete="off" aria-invalid={!item.label.trim()}
            aria-describedby={item.label.trim() ? undefined : `${id}-problem`} onChange={(event) => props.onName(event.target.value)} />
          {!item.label.trim() && <p className="msg bad" id={`${id}-problem`}>Give it a name.</p>}
        </div>
        {target.type === "unavailable" ? <div className="field" role="group" aria-labelledby={`${id}-set-up`}>
            <span className="label" id={`${id}-set-up`}>Set up on {hereName(platform)}</span>
            <div className="bench-set-up">{addKinds(fileManager(platform)).map(({ kind, label, icon }) => (
              <button key={kind} type="button" className="btn sm" onClick={(event) => kind === "app" ? pick(event) : props.onTarget(kind === "command" ? { type: kind, command: newShellCommand() } : blankTarget(kind, platform))}><Icon name={icon} />{label}</button>
            ))}</div>
          </div>
          : <TargetFields key={platform} target={target} platform={platform} typeChoice={false} typeLabel={false} chooseFolder onChange={(next, label) => props.onTarget(next, label)} />}
      </section>}
      {canRerunOnSwitch(target) && <section>
        <h3>On Switch</h3>
        <label className="bench-check">
          <input type="checkbox" aria-label="Run again on Switch" checked={reruns} onChange={(event) => props.onRerun(event.target.checked)} />
          <span><b>Run again on Switch</b><small>Switch opens apps that aren't running and skips everything else unless this is on.</small></span>
        </label>
      </section>}
      {last > 0 && <section aria-label="Opening order">
        <h3>Order</h3>
        {props.orderFiltered && <p className="bench-help">Clear the search to reorder.</p>}
        <div className="row bench-move">
          <button ref={earlier} type="button" className="btn sm" disabled={props.orderFiltered || index <= 0} onClick={() => move(index - 1, earlier, later)}><Icon name="up" />Earlier</button>
          <button ref={later} type="button" className="btn sm" disabled={props.orderFiltered || index === last} onClick={() => move(index + 1, later, earlier)}><Icon name="down" />Later</button>
          <span role="status">{nth(index + 1)} of {last + 1}</span>
        </div>
        {last > 7 && <div className="row">
          <button ref={toFirst} type="button" className="btn sm" disabled={props.orderFiltered || index <= 0} onClick={() => move(0, toFirst, toLast)}>Move to first</button>
          <button ref={toLast} type="button" className="btn sm" disabled={props.orderFiltered || index === last} onClick={() => move(last, toLast, toFirst)}>Move to last</button>
        </div>}
      </section>}
      <section>
        <div><button type="button" className="btn sm danger" onClick={props.onRemove}><Icon name="trash" />Remove from Bench</button></div>
      </section>
      {picking && createPortal(
        <Dialog title="Choose an app" eyebrow={item.label} className="bench-app-dialog" onClose={() => setPicking(false)}>
          <div className="dlg-body"><OtherApp target={target} platform={platform} onClose={() => setPicking(false)} onTarget={(next, name) => {
            props.onTarget(next, name);
            setPicking(false);
          }} /></div>
        </Dialog>, document.body)}
    </>
  );
}
