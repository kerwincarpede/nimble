import { Fragment, memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type PointerEventHandler, type ReactNode, type Ref, type WheelEvent } from "react";
import { Icon } from "../app/icons";
import type { BarDisplay, BarState, CapsuleId } from "./api";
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
import { repeatedGlyphs } from "./workspaceGlyphs";
import { limitSlots, missedNotch, linuxNotch, sameSlot, splitSlots, steppedWorkspace, wheelSteps, workspaceSlots, type WheelTravel } from "./workspaces";
import { PERCENTAGE_WIDGETS, widgetGroups } from "./widgets";
import { capsuleGroups } from "./capsules";
import { capsuleRow, presetValues } from "./preset";
import { barPresetStyle, presetStyle } from "./presetStyle";
import { FlankRoom } from "./themes/FlankRoom";
import { NameRoom } from "./themes/NameRoom";
import { TideRoom } from "./themes/TideRoom";
import { StopRoom } from "./themes/StopRoom";
import { themeOf } from "./themes/themes";
import { HaloShape } from "./HaloShape";
import { growsIsland } from "./island";
import { BarIsland } from "./BarIsland";
import { cameraZones, islandFlanks, type ZoneIds } from "./flanks";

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
  github: (trigger: HTMLButtonElement, pointer?: boolean) => void;
  toggleOverview: (trigger: HTMLButtonElement) => void;
  switchTo: (name: string) => void;
  stopAwake: () => void;
}

const ignore = () => {};
const NO_WIDGETS: readonly CapsuleId[] = [];
const NO_SLOTS: ReturnType<typeof workspaceSlots> = [];

const NO_ACTIONS: BarFaceActions = {
  cpu: ignore, memory: ignore, aiUsage: ignore, battery: ignore, volume: ignore, clock: ignore, network: ignore, bluetooth: ignore, teams: ignore, github: ignore,
  toggleOverview: ignore, switchTo: ignore, stopAwake: ignore,
};

const NO_BENCH: BenchNotchState = {
  shown: null, open: false, caught: null, fastFlash: 0, nodeRef: { current: null },
  onPointerEnter: ignore, onPointerLeave: ignore, onFocus: ignore, onBlur: ignore, closeNow: ignore,
};

const NO_NOTICE: LayoutNoticeState = { shown: null, open: false };
const NO_CAMERA = { width: 0, height: 0 };
const CAP_STYLES: CSSProperties[] = [];

function indexedCapStyle(index: number): CSSProperties {
  let style = CAP_STYLES[index];
  if (!style) {
    style = { "--cap-index": index } as CSSProperties;
    CAP_STYLES[index] = style;
  }
  return style;
}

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
  && previous.face === next.face
  && previous.repeated === next.repeated
  && previous.still === next.still);

export interface BarFaceProps {
  state: BarState;
  actions?: BarFaceActions;
  barRef?: Ref<HTMLElement>;
  failure?: string | null;
  bench?: BenchNotchState;
  onOpenBenchDetails?: () => void;
  notice?: LayoutNoticeState;
  detail?: ReactNode;
  keyboard?: boolean;
  hovering?: boolean;
  still?: boolean;
  wheelClicks?: boolean;
  onPointerMove?: PointerEventHandler;
  onPointerLeave?: PointerEventHandler;
}

export function BarFace({
  state, actions = NO_ACTIONS, barRef, failure = null, bench = NO_BENCH, onOpenBenchDetails = ignore,
  notice = NO_NOTICE, detail = null, keyboard = false, hovering = false, still = false, wheelClicks = false, onPointerMove, onPointerLeave,
}: BarFaceProps) {
  const panel = state.panel;
  const { display, workspaces } = state;
  const travel = useRef<WheelTravel>({ travelled: 0, at: 0 });
  const stepWorkspace = (steps: number) => {
    const name = steppedWorkspace(workspaceSlots(workspaces.rows, display.id).filter((slot) => slot.workspace.displayId === display.id), steps);
    if (name) actions.switchTo(name);
  };
  const latestStep = useRef(stepWorkspace);
  useLayoutEffect(() => { latestStep.current = stepWorkspace; });
  useEffect(() => {
    if (wheelClicks) latestStep.current(missedNotch(travel.current, performance.now()));
  }, [wheelClicks]);
  const onWorkspaceWheel = still || !workspaces.managing ? undefined : (event: WheelEvent<HTMLElement>) => {
    stepWorkspace(wheelSteps(travel.current, event, event.timeStamp, wheelClicks || (state.platform === "linux" && linuxNotch(event.nativeEvent))));
  };
  const rail = display.layout === "rail-left" || display.layout === "rail-right";
  const notched = !rail && display.notchHeight > 0 && display.notchWidth > 0;
  const { preset, look, geometry } = useMemo(() => dressed(display), [display]);
  const group = rail && preset.group === "tabs" ? "grouped" : preset.group;
  const notchTab = display.layout === "notch-tab";
  const capsuleLayout = display.layout === "capsules" || display.layout === "bottom" || notchTab;
  const theme = themeOf(look.data["data-skin"]);
  const glyphs = theme?.capsuleValues === "hover";
  const hiddenPercentages = display.hiddenPercentages ?? NO_WIDGETS;
  // Each number widget draws its icon while its own percentages are hidden; icon-only widgets
  // match them once every number widget's are hidden.
  const iconFor = (id: CapsuleId) => glyphs || hiddenPercentages.includes(id);
  const stateIcons = glyphs || PERCENTAGE_WIDGETS.every((id) => hiddenPercentages.includes(id));
  const segments = theme?.bar.segments === true;
  const rings = theme?.bar.rings === true;
  const face = theme?.bar.slots === "stations" ? "station" : theme?.bar.slots === "glyphs" ? "glyph" : theme?.bar.slots === "names" && !rail ? "name" : "number";
  const measured = theme?.bar.slots !== undefined;
  const flanked = Boolean(theme) && !measured;
  const problem = failure && (
    <span className="bar-error" role="alert" title={failure}><Icon name="warn" /> <span className={rail ? "visually-hidden" : "bar-error-text"}>{failure}</span></span>
  );
  const themeNotice = theme?.bar.notice;
  const renderWidget = (id: string) => {
    if (id === "cpu" || id === "memory") {
      return (
        <SystemWidget key={id} kind={id}
          iconOnly={id === "memory" && display.narrow && !measured} glyph={iconFor(id)} segments={segments} ring={rings} still={still} expanded={panel?.id === id}
          onClick={actions[id]} />
      );
    }
    if (id === "ai") {
      return (
        <AiUsageWidget key={id} expanded={panel?.id === "aiUsage"} glyph={iconFor(id)} segments={segments}
          most={look.data["data-skin"] ? (rail ? 1 : display.narrow ? 2 : 4) : undefined} onClick={actions.aiUsage} />
      );
    }
    if (id === "battery" || id === "volume" || id === "clock") {
      return <DeviceWidget key={id} kind={id} date={glyphs ? "none" : display.narrow || rail || display.shape?.length === "fit" ? "short" : "full"}
        stacked={rail} glyph={id !== "clock" ? iconFor(id) : stateIcons} ring={rings} expanded={panel?.id === id} onOpen={actions[id]} />;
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
  const [mostSlots, setMostSlots] = useState<number>();
  const buildButtons = (slots: ReturnType<typeof workspaceSlots>, most?: number) => {
    const visible = limitSlots(slots, most);
    const overflow = slots.length - visible.length;
    const repeated = face === "glyph" ? repeatedGlyphs(visible.map((slot) => slot.workspace.name)) : null;
    const items = visible.map((slot) => (
      <SteadyWorkspaceButton
        key={`workspace:${slot.workspace.name}`}
        slot={slot}
        onSwitch={actions.switchTo}
        onOverview={actions.toggleOverview}
        overviewOpen={panel?.id === "overview"}
        face={face}
        repeated={repeated?.has(slot.workspace.name)}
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

  const shape = display.shape;
  const atCamera = Boolean(shape) && notched && shape!.side === "top";
  const atNotch = theme?.bar.notch;
  const shapeShown = Boolean(shape && (shape.start.includes("workspaces") || shape.centre.includes("workspaces") || shape.end.includes("workspaces")));
  const shapeSlots = useMemo(
    () => (shape && shapeShown ? workspaceSlots(workspaces.rows, display.id) : []),
    [shape, shapeShown, workspaces.rows, display.id],
  );
  const shapeWorkspaceContent = !workspaces.managing || shapeSlots.length > 0;
  const sleeve = atCamera && atNotch === "sleeve" && shapeShown && shapeWorkspaceContent;
  const tabbed = atNotch === "sleeve" && display.notchHeight > 0 && Boolean(shape) && shape!.side !== "top";
  const broken = atCamera && shapeShown && atNotch !== "sleeve" && (atNotch === "split" || Boolean(shape?.centre.includes("workspaces")));
  const shapeZones = useMemo(() => {
    if (!shape) return null;
    const without = (ids: string[]) => tabbed ? ids.filter((id) => id !== "workspaces") : ids;
    return withCup(atCamera ? cameraZones(shape, broken ? "split" : sleeve ? "sleeve" : "placed")
      : [[without(shape.start), "start"], [without(shape.centre), "centre"], [without(shape.end), "end"]]);
  }, [shape, atCamera, broken, sleeve, tabbed]);
  const platform = state.platform ?? "macos";
  const readable = platform !== "macos" && preset.theme === "glass" && preset.tint < READABLE_TINT;
  const buttons = shapeShown && shapeWorkspaceContent ? buildButtons(shapeSlots, flanked ? mostSlots : undefined) : [];
  const [halfLeft, halfRight] = sleeve || broken ? splitSlots(buttons, true) : [[], []];
  const sleeveLeftCount = halfLeft.length;
  const shapeStyle = useMemo(() => {
    if (!shape) return undefined;
    return {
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
      ...(sleeve ? { "--sleeve-slots": String(sleeveLeftCount) } : {}),
      ...(readable ? { "--glass-tint": String(READABLE_TINT) } : {}),
    } as CSSProperties;
  }, [shape, look.style, display.notchHeight, display.notchWidth, display.notchOffset, display.windowSides, sleeve, sleeveLeftCount, readable]);
  const benchCamera = useMemo(
    () => (atCamera || (!shape && notched)
      ? { width: display.notchWidth, height: display.notchHeight, offset: display.notchOffset }
      : null),
    [atCamera, shape, notched, display.notchWidth, display.notchHeight, display.notchOffset],
  );
  const noticeAtCamera = shape ? (notice.shown?.style === "bar" ? notched : atCamera) && atNotch !== "gate" : notched;
  const noticeCamera = useMemo(
    () => (noticeAtCamera
      ? { width: display.notchWidth, height: display.notchHeight }
      : NO_CAMERA),
    [noticeAtCamera, display.notchWidth, display.notchHeight],
  );

  if (shape && shapeZones && shapeStyle) {
    const island = growsIsland(display);
    let capIndex = 0;
    const capStyle = () => still ? undefined : indexedCapStyle(capIndex++);
    const presetWorkspaces = (run: string, beside?: "left" | "right") => {
      if (!shapeWorkspaceContent) return null;
      const half = run === "workspaces:left" ? "left" : run === "workspaces:right" ? "right" : null;
      const shownSlots = half === "left" ? halfLeft : half === "right" ? halfRight : buttons;
      return (
        <nav key={run} data-panel-owner aria-label={half ? `Workspaces, ${half} of the camera` : "Workspaces"} data-half={half ?? undefined} data-beside={beside} onWheel={onWorkspaceWheel}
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
    const zones = shapeZones;
    const hasBench = Boolean(bench.shown || bench.caught || bench.fastFlash);
    const benchRun = !rail && (!still || hasBench) && (
      <NotchBenchProgress notch={bench} preset={display.preset} side={shape.side === "bottom" ? "bottom" : "top"} onOpenDetails={onOpenBenchDetails}
        top={shape.length === "full" ? shape.thickness : shape.margin + shape.thickness}
        camera={benchCamera} />
    );
    const layoutChange = !rail && (!still || notice.shown) ? <>
      <LayoutAnnouncement notice={notice.shown} />
      {notice.shown && <LayoutNoticeCard
        key={notice.shown.style}
        notice={notice.shown}
        open={notice.open}
        speed={preset.speed}
        camera={noticeCamera}
        blackCentre={!capsuleLayout || preset.sleeve === "black"}
        corner={themeNotice?.corner ?? preset.sleeveR}
        flare={themeNotice?.flare ?? preset.flare}
        fullBar={display.layout === "full"}
        capsules={theme?.bar.body === "capsules"}
        ears={theme?.bar.ears}
        floats={themeNotice?.floats}
        covers={!measured}
      />}
    </> : null;
    return (
      <main ref={barRef} className={`workspace-bar bar-preset bar-${display.layout}${rail ? " bar-rail" : ""}`} style={shapeStyle} data-narrow={display.narrow || undefined}
        data-side={shape.side} data-length={shape.length} data-align={shape.align} data-finish={shape.finish} data-platform={platform}
        data-notch={atCamera || undefined} data-problem={Boolean(themedProblem) || undefined} data-island={island || undefined} data-keyboard={keyboard || undefined} {...look.data}
        data-hover={hovering || undefined} onPointerOver={onPointerMove} onPointerMove={onPointerMove} onPointerLeave={onPointerLeave}>
        {flanked && <FlankRoom key={look.data["data-skin"]} state={state} failure={failure} slots={workspaces.managing && !tabbed ? shapeSlots : NO_SLOTS} most={mostSlots} onMost={setMostSlots} />}
        {theme?.bar.slots === "names" && <NameRoom state={state} problem={Boolean(themedProblem)} notice={notice.shown} />}
        {theme?.bar.slots === "glyphs" && <TideRoom state={state} failure={failure} notice={notice.shown} />}
        {theme?.bar.slots === "stations" && <StopRoom state={state} failure={failure} notice={notice.shown} />}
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
          <nav data-panel-owner aria-label="Workspaces" className="bar-theme-sleeve" onWheel={onWorkspaceWheel}>
            <div className="bar-workspace-row">{workspaces.managing ? halfLeft : <ManagementOff />}</div>
            <div className="bar-workspace-row">{workspaces.managing && halfRight}</div>
          </nav>
        )}
        {!themedProblem && problem}
        {benchRun}
        {detail}
      </main>
    );
  }

  if (!notchTab) return null;

  const shown = widgetGroups(display.widgets).centre.includes("workspaces");
  const slots = workspaceSlots(workspaces.rows, display.id);
  const workspaceContent = shown && (!workspaces.managing || slots.length > 0);
  const split = notched || preset.extCam;
  const [left, right] = splitSlots(buildButtons(slots), split);
  const tab = workspaceContent ? (
    <nav data-panel-owner aria-label="Workspaces" onWheel={onWorkspaceWheel}
      className={`bar-centre${split ? " bar-split" : ""}`}>
      <div className="bar-workspace-row">
        {workspaces.managing ? left : <ManagementOff />}
      </div>
      {split && <div className="bar-workspace-row">{workspaces.managing && right}</div>}
      {preset.sweep && <span className="bar-sweep" aria-hidden="true"><i /></span>}
    </nav>
  ) : null;
  const className = `workspace-bar bar-notch-tab bar-capsules${display.narrow ? " bar-narrow" : ""}`;
  const hasBench = Boolean(bench.shown || bench.caught || bench.fastFlash);
  const benchRun = (!still || hasBench) && (
    <NotchBenchProgress notch={bench} preset={display.preset} side="top" onOpenDetails={onOpenBenchDetails}
      top={Math.max(display.notchHeight, preset.extH)}
      camera={benchCamera} />
  );
  const layoutChange = !still || notice.shown ? <>
    <LayoutAnnouncement notice={notice.shown} />
    {notice.shown && <LayoutNoticeCard
      key={notice.shown.style}
      notice={notice.shown}
      open={notice.open}
      speed={preset.speed}
      camera={noticeCamera}
      blackCentre={preset.sleeve === "black"}
      corner={themeNotice?.corner ?? preset.sleeveR}
      flare={themeNotice?.flare ?? preset.flare}
      fullBar={false}
    />}
  </> : null;
  return (
    <main ref={barRef} className={className} style={geometry} data-keyboard={keyboard || undefined} {...look.data}
      data-hover={hovering || undefined} onPointerOver={onPointerMove} onPointerMove={onPointerMove} onPointerLeave={onPointerLeave}>
      {layoutChange}
      {tab}
      {benchRun}
      {problem}
      {detail}
    </main>
  );
}
