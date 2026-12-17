import { Fragment, Suspense, lazy, memo, useMemo, type CSSProperties, type PointerEventHandler, type ReactNode, type Ref } from "react";
import { Icon } from "../app/icons";
import type { BarDisplay, BarState } from "./api";
import { NotchBenchProgress } from "./bench/NotchBenchProgress";
import type { BenchNotchState } from "./bench/useBenchNotch";
import { LayoutAnnouncement, LayoutNoticeCard } from "./notice/LayoutNoticeCard";
import type { LayoutNoticeState } from "./notice/useLayoutNotice";
import { DeviceWidget } from "./device/DeviceWidget";
import { DisplayAwakeCup } from "./device/DisplayAwake";
import { FrontAppWidget } from "./front-app/FrontAppWidget";
import { AiUsageWidget } from "./ai-usage/AiUsageWidget";
import { BluetoothWidget } from "./bluetooth/BluetoothWidget";
import { NetworkWidget } from "./network/NetworkWidget";
import { TeamsWidget } from "./teams/TeamsWidget";
import { GithubWidget } from "./github/GithubWidget";
import { SystemWidget } from "./system/SystemWidget";
import { ManagementOff, WorkspaceButton, type WorkspaceButtonProps } from "./WorkspaceButtons";
import { limitSlots, sameSlot, splitSlots, workspaceSlots } from "./workspaces";
import { widgetGroups, workspacesZone } from "./widgets";
import { capsuleGroups } from "./capsules";
import { capsuleRow, presetValues } from "./preset";
import { barPresetStyle, presetStyle } from "./presetStyle";
import { themeOf } from "./themes/themes";
import { HaloShape } from "./HaloShape";
import { growsIsland } from "./island";
import { BarIsland } from "./BarIsland";
import { cameraZones, islandFlanks, type ZoneIds } from "./flanks";

const CentreWing = lazy(() => import("./centre-wing/CentreWing").then(({ CentreWing }) => ({ default: CentreWing })));

const WING_RADIUS = 11;

/** The least tint that keeps a glass preset readable without native blur. */
const READABLE_TINT = 0.82;

export interface BarFaceActions {
  cpu: (event: React.MouseEvent<HTMLButtonElement>) => void;
  memory: (event: React.MouseEvent<HTMLButtonElement>) => void;
  aiUsage: (event: React.MouseEvent<HTMLButtonElement>) => void;
  battery: (trigger: HTMLButtonElement) => void;
  volume: (trigger: HTMLButtonElement) => void;
  clock: (trigger: HTMLButtonElement) => void;
  network: (trigger: HTMLButtonElement) => void;
  bluetooth: (trigger: HTMLButtonElement) => void;
  teams: (trigger: HTMLButtonElement) => void;
  github: (trigger: HTMLButtonElement) => void;
  toggleOverview: (trigger: HTMLButtonElement) => void;
  switchTo: (name: string) => void;
  stopAwake: () => void;
}

const ignore = () => {};

const NO_ACTIONS: BarFaceActions = {
  cpu: ignore, memory: ignore, aiUsage: ignore, battery: ignore, volume: ignore, clock: ignore, network: ignore, bluetooth: ignore, teams: ignore, github: ignore,
  toggleOverview: ignore, switchTo: ignore, stopAwake: ignore,
};

const NO_BENCH: BenchNotchState = {
  shown: null, open: false, fastFlash: 0, nodeRef: { current: null },
  onPointerEnter: ignore, onPointerLeave: ignore, onFocus: ignore, onBlur: ignore, closeNow: ignore,
};

const NO_NOTICE: LayoutNoticeState = { shown: null, open: false };

/** A zone's capsules split at Workspaces, which is always a capsule of its own. */
function zoneRuns(ids: string[]): (string | string[])[] {
  const runs: (string | string[])[] = [];
  for (const id of ids) {
    const last = runs[runs.length - 1];
    if (id === "workspaces" || id.startsWith("workspaces:")) runs.push(id);
    else if (Array.isArray(last)) last.push(id);
    else runs.push([id]);
  }
  return runs;
}

const BESIDE: Partial<Record<ZoneIds[1], "left" | "right">> = { "camera-left": "left", "camera-right": "right" };

/** The zones in order, with the Display awake cup before the battery, as Nimble places it. */
function withCup(zones: ZoneIds[]): ZoneIds[] {
  for (const target of ["battery", "volume", "clock"]) {
    const found = zones.find(([ids]) => ids.includes(target));
    if (found) {
      const at = found[0].indexOf(target);
      found[0] = [...found[0].slice(0, at), "cup", ...found[0].slice(at)];
      return zones;
    }
  }
  const last = zones[zones.length - 1];
  last[0] = [...last[0], "cup"];
  return zones;
}

function dressed(display: BarDisplay) {
  const preset = presetValues(display.preset);
  if (display.shape) return { preset, look: barPresetStyle(display.preset, preset), geometry: undefined };
  const look = presetStyle(display.preset, preset);
  const rail = display.layout === "rail-left" || display.layout === "rail-right";
  const notched = !rail && display.notchHeight > 0 && display.notchWidth > 0;
  const capsuleLayout = display.layout === "capsules" || display.layout === "bottom" || display.layout === "notch-tab";
  const geometry = {
    "--bar-height": `${Math.max(capsuleLayout ? capsuleRow(preset, display.notchHeight > 0) : 32, display.notchHeight)}px`,
    "--notch-height": `${display.notchHeight}px`,
    "--sleeve-height": `${notched ? display.notchHeight : preset.extH}px`,
    "--bar-camera-width": `${display.notchWidth}px`,
    "--bar-camera-offset": `${display.notchOffset}px`,
    ...(display.windowSides ? {
      "--cap-side-start": `${display.windowSides.left}px`,
      "--cap-side-end": `${display.windowSides.right}px`,
    } : {}),
    ...look.style,
  } as CSSProperties;
  return { preset, look, geometry };
}

const SteadyWorkspaceButton = memo(function SteadyWorkspaceButton(props: WorkspaceButtonProps) {
  return <WorkspaceButton {...props} />;
}, (previous, next) => sameSlot(previous.slot, next.slot)
  && previous.overviewOpen === next.overviewOpen
  && previous.onSwitch === next.onSwitch
  && previous.onOverview === next.onOverview
  && previous.still === next.still);

export interface BarFaceProps {
  state: BarState;
  actions?: BarFaceActions;
  barRef?: Ref<HTMLElement>;
  failure?: string | null;
  fold?: number | null;
  bench?: BenchNotchState;
  onOpenBenchDetails?: () => void;
  notice?: LayoutNoticeState;
  detail?: ReactNode;
  keyboard?: boolean;
  hovering?: boolean;
  still?: boolean;
  onPointerMove?: PointerEventHandler;
  onPointerLeave?: PointerEventHandler;
}

export function BarFace({
  state, actions = NO_ACTIONS, barRef, failure = null, fold = null, bench = NO_BENCH, onOpenBenchDetails = ignore,
  notice = NO_NOTICE, detail = null, keyboard = false, hovering = false, still = false, onPointerMove, onPointerLeave,
}: BarFaceProps) {
  const panel = state.panel;
  const { display, workspaces } = state;
  const rail = display.layout === "rail-left" || display.layout === "rail-right";
  const notched = !rail && display.notchHeight > 0 && display.notchWidth > 0;
  const { preset, look, geometry } = useMemo(() => dressed(display), [display]);
  const group = rail && preset.group === "tabs" ? "grouped" : preset.group;
  const notchTab = display.layout === "notch-tab";
  const capsuleLayout = display.layout === "capsules" || display.layout === "bottom" || notchTab;
  const theme = themeOf(look.data["data-skin"]);
  const glyphs = theme?.capsuleValues === "hover";
  const stateIcons = glyphs || display.showPercentages === false;
  const segments = theme?.bar.segments === true;
  const problem = failure && (
    <span className="bar-error" role="alert" title={failure}><Icon name="warn" /> <span className={rail ? "visually-hidden" : "bar-error-text"}>{failure}</span></span>
  );
  const themeNotice = theme?.bar.notice;
  const renderWidget = (id: string) => {
    if (id === "cpu" || id === "memory") {
      return (
        <SystemWidget key={id} kind={id}
          iconOnly={id === "memory" && display.narrow} glyph={stateIcons} segments={segments} still={still} expanded={panel?.id === id}
          onClick={actions[id]} />
      );
    }
    if (id === "ai") {
      return (
        <AiUsageWidget key={id} expanded={panel?.id === "aiUsage"} glyph={stateIcons} segments={segments}
          most={look.data["data-skin"] ? (rail ? 1 : display.narrow ? 2 : 4) : undefined} onClick={actions.aiUsage} />
      );
    }
    if (id === "battery" || id === "volume" || id === "clock") {
      return <DeviceWidget key={id} kind={id} date={glyphs ? "none" : display.narrow || rail || display.shape?.length === "fit" ? "short" : "full"}
        stacked={rail && !glyphs} glyph={stateIcons} expanded={panel?.id === id} onOpen={actions[id]} />;
    }
    if (id === "network") {
      return <NetworkWidget key={id} glyph={stateIcons} expanded={panel?.id === id} onOpen={actions.network} />;
    }
    if (id === "bluetooth") {
      return <BluetoothWidget key={id} glyph={stateIcons} expanded={panel?.id === id} onOpen={actions.bluetooth} />;
    }
    if (id === "teams") {
      return <TeamsWidget key={id} glyph={stateIcons} expanded={panel?.id === id} onOpen={actions.teams} />;
    }
    if (id === "github") {
      return <GithubWidget key={id} glyph={stateIcons} expanded={panel?.id === id} onOpen={actions.github} />;
    }
    if (id === "frontApp") {
      return state.frontApp && <FrontAppWidget key={id} app={state.frontApp} iconOnly={display.narrow || rail || glyphs} />;
    }
    return null;
  };
  const buildButtons = (slots: ReturnType<typeof workspaceSlots>) => {
    const visible = limitSlots(slots);
    const overflow = slots.length - visible.length;
    const items = visible.map((slot) => (
      <SteadyWorkspaceButton
        key={`workspace:${slot.workspace.name}`}
        slot={slot}
        onSwitch={actions.switchTo}
        onOverview={actions.toggleOverview}
        overviewOpen={panel?.id === "overview"}
        still={still}
      />
    ));
    if (overflow) {
      items.push(
        <button key="overflow" type="button" className="bar-slot bar-overflow"
          aria-label={`${overflow} more Workspaces`} aria-haspopup="dialog" aria-expanded={panel?.id === "overview"}
          data-panel-trigger onClick={(event) => actions.toggleOverview(event.currentTarget)}>
          +{overflow}
        </button>,
      );
    }
    return items;
  };

  if (display.shape) {
    const shape = display.shape;
    const atCamera = notched && shape.side === "top";
    const atNotch = theme?.bar.notch;
    const island = growsIsland(display);
    const shown = shape.start.includes("workspaces") || shape.centre.includes("workspaces") || shape.end.includes("workspaces");
    const slots = shown ? workspaceSlots(workspaces.rows, display.id) : [];
    const workspaceContent = !workspaces.managing || slots.length > 0;
    const buttons = shown && workspaceContent ? buildButtons(slots) : [];
    const sleeve = atCamera && atNotch === "sleeve" && shown && workspaceContent;
    const tabbed = atNotch === "sleeve" && display.notchHeight > 0 && shape.side !== "top";
    const broken = atCamera && shown && atNotch !== "sleeve" && (atNotch === "split" || shape.centre.includes("workspaces"));
    const [halfLeft, halfRight] = sleeve || broken ? splitSlots(buttons, true) : [[], []];
    let capIndex = 0;
    const capStyle = () => still ? undefined : { "--cap-index": capIndex++ } as CSSProperties;
    const presetWorkspaces = (run: string, beside?: "left" | "right") => {
      if (!workspaceContent) return null;
      const half = run === "workspaces:left" ? "left" : run === "workspaces:right" ? "right" : null;
      const shownSlots = half === "left" ? halfLeft : half === "right" ? halfRight : buttons;
      return (
        <nav key={run} data-panel-owner aria-label={half ? `Workspaces, ${half} of the camera` : "Workspaces"} data-half={half ?? undefined} data-beside={beside}
          className="bar-cap bar-workspaces-capsule bar-preset-workspaces" style={capStyle()}>
          {workspaces.managing ? shownSlots : half !== "right" && <ManagementOff />}
        </nav>
      );
    };
    const cup = still ? null : <DisplayAwakeCup key="display-awake" glyph={glyphs} onStop={actions.stopAwake} />;
    const themedProblem = Boolean(look.data["data-skin"]) && problem;
    const capsulesOf = ([ids, name]: ZoneIds) => zoneRuns(ids).map((run) => typeof run === "string"
      ? presetWorkspaces(run, BESIDE[name])
      : capsuleGroups(run, group).map((members) => (
        <div key={members.join(",")} className="bar-cap" data-beside={BESIDE[name]} style={capStyle()}>
          {members.map((id) => id === "cup" ? cup : renderWidget(id))}
        </div>
      )));
    const zone = (parts: ZoneIds[], name: string) => (
      <div key={name} className={`bar-preset-zone bar-preset-${name}`} data-panel-owner>
        {parts.map((part) => <Fragment key={part[1]}>{capsulesOf(part)}</Fragment>)}
        {themedProblem && name === "end" && (
          <div key="problem" className="bar-cap bar-error-cap" style={capStyle()}>{problem}</div>
        )}
      </div>
    );
    const islandOfZone = (part: ZoneIds) => <BarIsland key={part[1]} zone={part[1]}>{zone([part], part[1])}</BarIsland>;
    const without = (ids: string[]) => tabbed ? ids.filter((id) => id !== "workspaces") : ids;
    const zones = withCup(atCamera ? cameraZones(shape, broken ? "split" : sleeve ? "sleeve" : "placed")
      : [[without(shape.start), "start"], [without(shape.centre), "centre"], [without(shape.end), "end"]]);
    const platform = state.platform ?? "macos";
    const readable = platform !== "macos" && preset.theme === "glass" && preset.tint < READABLE_TINT;
    const shapeStyle = {
      ...look.style,
      "--preset-thickness": `${shape.thickness}px`,
      "--preset-margin": `${shape.margin}px`,
      "--preset-radius": `${shape.radius}px`,
      ...(display.notchHeight ? { "--notch-height": `${display.notchHeight}px` } : {}),
      ...(display.notchWidth ? { "--bar-camera-width": `${display.notchWidth}px` } : {}),
      ...(display.notchOffset ? { "--bar-camera-offset": `${display.notchOffset}px` } : {}),
      ...(display.windowSides ? {
        "--cap-side-start": `${display.windowSides.left}px`,
        "--cap-side-end": `${display.windowSides.right}px`,
      } : {}),
      ...(sleeve ? { "--sleeve-slots": String(halfLeft.length) } : {}),
      ...(readable ? { "--glass-tint": String(READABLE_TINT) } : {}),
    } as CSSProperties;
    const floatingBench = !rail && bench.shown ? (
      <div className="bar-bench-floating">
        <NotchBenchProgress
          bench={bench.shown}
          open={bench.open}
          nodeRef={bench.nodeRef}
          onPointerEnter={bench.onPointerEnter}
          onPointerLeave={bench.onPointerLeave}
          onFocus={bench.onFocus}
          onBlur={bench.onBlur}
          onOpenDetails={onOpenBenchDetails}
        />
      </div>
    ) : null;
    const layoutChange = !rail && (!still || notice.shown) ? <>
      <LayoutAnnouncement notice={notice.shown} />
      {notice.shown && <LayoutNoticeCard
        key={notice.shown.style}
        notice={notice.shown}
        open={notice.open}
        speed={preset.speed}
        camera={notched && theme?.bar.notch !== "gate" ? { width: display.notchWidth, height: display.notchHeight } : { width: 0, height: 0 }}
        blackCentre={!capsuleLayout || preset.sleeve === "black"}
        corner={themeNotice?.corner ?? preset.sleeveR}
        flare={themeNotice?.flare ?? preset.flare}
        fullBar={display.layout === "full"}
      />}
    </> : null;
    return (
      <main ref={barRef} className={`workspace-bar bar-preset bar-${display.layout}${rail ? " bar-rail" : ""}`} style={shapeStyle} data-narrow={display.narrow || undefined}
        data-side={shape.side} data-length={shape.length} data-align={shape.align} data-finish={shape.finish} data-platform={platform}
        data-notch={atCamera || undefined} data-problem={Boolean(themedProblem) || undefined} data-island={island || undefined} data-keyboard={keyboard || undefined} {...look.data}
        data-hover={hovering || undefined} onPointerOver={onPointerMove} onPointerMove={onPointerMove} onPointerLeave={onPointerLeave}>
        {layoutChange}
        {island && (
          <HaloShape session={panel?.session ?? null} layout={`${shape.side}:${shape.length}:${atCamera}:${display.notchWidth}:${display.notchOffset}`} />
        )}
        {shape.length === "islands"
          ? broken || (atCamera && shape.centre.length > 0)
            ? islandFlanks(zones).map(([flank, islands]) => <div key={flank} className="bar-preset-flank" data-flank={flank}>{islands.map(islandOfZone)}</div>)
            : zones.map(islandOfZone)
          : <div className="bar-preset-surface">{atCamera
            ? [zone(zones.slice(0, 2), "start"), zone(zones.slice(2), "end")]
            : zones.map((part) => zone([part], part[1]))}</div>}
        {atCamera && display.drawnNotch && <span className="bar-drawn-notch" aria-hidden="true" />}
        {sleeve && (
          <nav data-panel-owner aria-label="Workspaces" className="bar-theme-sleeve">
            <div className="bar-workspace-row">{workspaces.managing ? halfLeft : <ManagementOff />}</div>
            <div className="bar-workspace-row">{workspaces.managing && halfRight}</div>
          </nav>
        )}
        {!themedProblem && problem}
        {floatingBench}
        {detail}
      </main>
    );
  }

  const groups = widgetGroups(state.display.widgets);
  const { wsPlace } = preset;
  const workspacesLeft = !workspacesZone(display.widgets)
    && display.layout === "capsules" && (wsPlace === "left" || (wsPlace === "auto" && !notched));
  const inline = workspacesLeft || groups.left.includes("workspaces") || groups.right.includes("workspaces");
  const split = (notched || (capsuleLayout && preset.extCam)) && !inline;
  const slots = workspaceSlots(workspaces.rows, display.id);
  const workspaceContent = !workspaces.managing || slots.length > 0;
  const buttons = buildButtons(slots);
  const centreWing = display.layout === "centre-wing";
  const [left, right] = splitSlots(buttons, split || centreWing);
  const widget = (id: string) => {
    if (id !== "workspaces") return renderWidget(id);
    if (!workspaceContent) return null;
    const benchInCentre = !inline && Boolean(bench.shown);
    const benchOpen = benchInCentre && bench.open;
    return (
      <nav key={id} data-panel-owner aria-label="Workspaces"
        data-bench={benchOpen ? "open" : undefined}
        data-bench-fast={bench.fastFlash > 0 || undefined}
        className={inline ? "bar-cap bar-workspaces-capsule" : `bar-centre${split ? " bar-split" : ""}`}>
        <div className="bar-workspace-row" inert={benchOpen || undefined}>
          {workspaces.managing ? left : <ManagementOff />}
        </div>
        {split && <div className="bar-workspace-row" inert={benchOpen || undefined}>{workspaces.managing && right}</div>}
        {benchInCentre && bench.shown && (
          <NotchBenchProgress
            bench={bench.shown}
            open={bench.open}
            nodeRef={bench.nodeRef}
            onPointerEnter={bench.onPointerEnter}
            onPointerLeave={bench.onPointerLeave}
            onFocus={bench.onFocus}
            onBlur={bench.onBlur}
            onOpenDetails={onOpenBenchDetails}
          />
        )}
        {bench.fastFlash > 0 && (
          <span key={bench.fastFlash} className="bar-bench-fast-rim" aria-hidden="true" />
        )}
        {capsuleLayout && !inline && preset.sweep && <span className="bar-sweep" aria-hidden="true"><i /></span>}
      </nav>
    );
  };
  const cup = still ? null : <DisplayAwakeCup key="display-awake" glyph={glyphs} onStop={actions.stopAwake} />;
  const cupBefore = groups.right.includes("battery") ? "battery"
    : groups.right.find((id) => id === "volume" || id === "clock");
  const rightIds = still ? groups.right : cupBefore
    ? groups.right.flatMap((id) => id === cupBefore ? ["cup", id] : [id])
    : [...groups.right, "cup"];
  const rightWidgets = () => still ? groups.right.map(widget) : cupBefore
    ? groups.right.flatMap((id) => id === cupBefore ? [cup, widget(id)] : [widget(id)])
    : [...groups.right.map(widget), cup];
  const capsule = (members: string[], side: string, index: number) => (
    <div key={`${side}:${members.join(",")}`} className={`bar-cap${group === "tabs" ? " bar-tab" : ""}`}
      style={{ "--cap-index": index } as CSSProperties}>
      {members.map((id) => id === "cup" ? cup : widget(id))}
    </div>
  );
  const capsules = (ids: string[], side: string) => capsuleGroups(ids, group).map((members, index) => capsule(members, side, index));
  const sideCapsules = (ids: string[], side: string) => {
    if (!ids.includes("workspaces")) return capsules(ids, side);
    let index = 0;
    return zoneRuns(ids).flatMap((run) => typeof run === "string"
      ? [widget("workspaces")]
      : capsuleGroups(run, group).map((members) => capsule(members, side, index++)));
  };
  const className = `workspace-bar bar-${display.layout}${notchTab || display.layout === "bottom" ? " bar-capsules" : ""}${rail ? " bar-rail" : ""}${display.narrow ? " bar-narrow" : ""}`;

  const benchFloats = workspacesLeft || centreWing || !groups.centre.includes("workspaces") || !workspaceContent;
  const floatingBench = benchFloats && bench.shown ? (
    <div className="bar-bench-floating">
      <NotchBenchProgress
        bench={bench.shown}
        open={bench.open}
        nodeRef={bench.nodeRef}
        onPointerEnter={bench.onPointerEnter}
        onPointerLeave={bench.onPointerLeave}
        onFocus={bench.onFocus}
        onBlur={bench.onBlur}
        onOpenDetails={onOpenBenchDetails}
      />
    </div>
  ) : null;
  const layoutChange = !still || notice.shown ? <>
    <LayoutAnnouncement notice={notice.shown} />
    {notice.shown && <LayoutNoticeCard
      key={notice.shown.style}
      notice={notice.shown}
      open={notice.open}
      speed={preset.speed}
      camera={notched ? { width: display.notchWidth, height: display.notchHeight } : { width: 0, height: 0 }}
      blackCentre={!capsuleLayout || preset.sleeve === "black"}
      corner={centreWing ? WING_RADIUS : themeNotice?.corner ?? preset.sleeveR}
      flare={centreWing ? WING_RADIUS : themeNotice?.flare ?? preset.flare}
      fullBar={display.layout === "full"}
    />}
  </> : null;
  const barFastFlash = !centreWing && !rail && (!workspaceContent || !groups.centre.includes("workspaces")) && bench.fastFlash > 0 ? (
    <span key={bench.fastFlash} className="bar-bench-fast-rim bar-bench-fast-bar" aria-hidden="true" />
  ) : null;

  if (centreWing) {
    return (
      <main ref={barRef} className={className} style={geometry} data-keyboard={keyboard || undefined} {...look.data}
        data-hover={hovering || undefined} onPointerOver={onPointerMove} onPointerMove={onPointerMove} onPointerLeave={onPointerLeave}>
        {layoutChange}
        <Suspense fallback={null}>
          <CentreWing
            leading={<div className="bar-leading">{groups.left.map(widget)}{problem}</div>}
            trailing={<div className="bar-trailing">{rightWidgets()}</div>}
            workspaces={workspaceContent && groups.centre.includes("workspaces") ? [
              workspaces.managing ? left : <ManagementOff />,
              workspaces.managing && right.length > 0 ? right : null,
            ] : null}
            notched={notched}
            limit={display.wingLimit ?? 1}
            presentation={state.wing}
            fold={fold}
            fastFlash={bench.fastFlash}
          />
        </Suspense>
        {floatingBench}
        {detail}
      </main>
    );
  }
  if (rail) {
    return (
      <main ref={barRef} className={className} style={geometry} data-keyboard={keyboard || undefined} {...look.data}
        data-hover={hovering || undefined} onPointerOver={onPointerMove} onPointerMove={onPointerMove} onPointerLeave={onPointerLeave}>
        <div className="bar-rail-top" data-panel-owner>
          {sideCapsules(groups.left, "left")}
        </div>
        <hr className="bar-divider" />
        <div className="bar-rail-middle">{groups.centre.filter((id) => id !== "workspaces").map(widget)}</div>
        <div className="bar-rail-bottom" data-panel-owner>
          {problem}
          {sideCapsules(rightIds, "right")}
        </div>
        {detail}
      </main>
    );
  }
  if (notchTab) {
    return (
      <main ref={barRef} className={className} style={geometry} data-keyboard={keyboard || undefined} {...look.data}
        data-hover={hovering || undefined} onPointerOver={onPointerMove} onPointerMove={onPointerMove} onPointerLeave={onPointerLeave}>
        {layoutChange}
        {groups.centre.filter((id) => id === "workspaces").map(widget)}
        {barFastFlash}
        {floatingBench}
        {problem}
        {detail}
      </main>
    );
  }
  if (display.layout === "capsules" || display.layout === "bottom") {
    return (
      <main ref={barRef} className={className} style={geometry} data-keyboard={keyboard || undefined} {...look.data}
        data-hover={hovering || undefined} onPointerOver={onPointerMove} onPointerMove={onPointerMove} onPointerLeave={onPointerLeave}>
        {layoutChange}
        <div className="bar-leading" data-panel-owner>
          {workspacesLeft && groups.centre.map(widget)}
          {sideCapsules(groups.left, "left")}
          {problem}
        </div>
        {!workspacesLeft && groups.centre.map(widget)}
        {barFastFlash}
        <div className="bar-trailing-track">
          <div className="bar-trailing" data-panel-owner>{sideCapsules(rightIds, "right")}</div>
        </div>
        {floatingBench}
        {detail}
      </main>
    );
  }
  return (
    <main ref={barRef} className={className} style={geometry} data-keyboard={keyboard || undefined} {...look.data}
      data-hover={hovering || undefined} onPointerOver={onPointerMove} onPointerMove={onPointerMove} onPointerLeave={onPointerLeave}>
      {layoutChange}
      <div className="bar-leading" data-panel-owner>
        {groups.left.map(widget)}
        {problem}
      </div>
      {groups.centre.map(widget)}
      {barFastFlash}
      <div className="bar-trailing-track">
        <div className="bar-trailing" data-panel-owner>
          {rightWidgets()}
        </div>
      </div>
      {floatingBench}
      {detail}
    </main>
  );
}
