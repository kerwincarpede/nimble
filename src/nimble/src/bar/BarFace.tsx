import { Fragment, Suspense, lazy, memo, type CSSProperties, type PointerEventHandler, type ReactNode, type Ref } from "react";
import { Icon } from "../app/icons";
import type { BarState } from "./api";
import { NotchBenchProgress } from "./bench/NotchBenchProgress";
import type { BenchNotchState } from "./bench/useBenchNotch";
import { LayoutAnnouncement, LayoutNoticeCard } from "./notice/LayoutNoticeCard";
import type { LayoutNoticeState } from "./notice/useLayoutNotice";
import { DeviceWidget } from "./device/DeviceWidget";
import { DisplayAwakeCup } from "./device/DisplayAwake";
import { FrontAppWidget } from "./front-app/FrontAppWidget";
import { AiUsageWidget } from "./ai-usage/AiUsageWidget";
import { SystemWidget } from "./system/SystemWidget";
import { ManagementOff, WorkspaceButton, type WorkspaceButtonProps } from "./WorkspaceButtons";
import { limitSlots, sameSlot, splitSlots, workspaceSlots } from "./workspaces";
import { widgetGroups, workspacesZone } from "./widgets";
import { capsuleGroups } from "./capsules";
import { capsuleRow, presetValues } from "./preset";
import { presetStyle } from "./presetStyle";
import { themeOf } from "./themes/themes";
import { HaloShape } from "./HaloShape";
import { growsIsland } from "./island";

const CentreWing = lazy(() => import("./centre-wing/CentreWing").then(({ CentreWing }) => ({ default: CentreWing })));

const WING_RADIUS = 11;
const EMBER_NOTICE_CORNER = 6;

/** The least tint that keeps a glass preset readable without native blur. */
const READABLE_TINT = 0.82;

export interface BarFaceActions {
  cpu: (event: React.MouseEvent<HTMLButtonElement>) => void;
  memory: (event: React.MouseEvent<HTMLButtonElement>) => void;
  aiUsage: (event: React.MouseEvent<HTMLButtonElement>) => void;
  battery: (trigger: HTMLButtonElement) => void;
  volume: (trigger: HTMLButtonElement) => void;
  clock: (trigger: HTMLButtonElement) => void;
  toggleOverview: (trigger: HTMLButtonElement) => void;
  switchTo: (name: string) => void;
  stopAwake: () => void;
}

const ignore = () => {};

const NO_ACTIONS: BarFaceActions = {
  cpu: ignore, memory: ignore, aiUsage: ignore, battery: ignore, volume: ignore, clock: ignore,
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

const ZONES = ["start", "centre", "end"] as const;

/** The zones in order, with the Display awake cup before the battery, as Nimble places it. */
function withCup(shape: { start: string[]; centre: string[]; end: string[] }): [string[], string][] {
  const zones: [string[], string][] = ZONES.map((name) => [shape[name], name]);
  for (const target of ["battery", "volume", "clock"]) {
    const found = zones.find(([ids]) => ids.includes(target));
    if (found) {
      const at = found[0].indexOf(target);
      found[0] = [...found[0].slice(0, at), "cup", ...found[0].slice(at)];
      return zones;
    }
  }
  zones[2][0] = [...zones[2][0], "cup"];
  return zones;
}

const SteadyWorkspaceButton = memo(function SteadyWorkspaceButton(props: WorkspaceButtonProps) {
  return <WorkspaceButton {...props} />;
}, (previous, next) => sameSlot(previous.slot, next.slot)
  && previous.overviewOpen === next.overviewOpen
  && previous.onSwitch === next.onSwitch
  && previous.onOverview === next.onOverview);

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
  onPointerMove?: PointerEventHandler;
  onPointerLeave?: PointerEventHandler;
}

export function BarFace({
  state, actions = NO_ACTIONS, barRef, failure = null, fold = null, bench = NO_BENCH, onOpenBenchDetails = ignore,
  notice = NO_NOTICE, detail = null, keyboard = false, hovering = false, onPointerMove, onPointerLeave,
}: BarFaceProps) {
  const panel = state.panel;
  const groups = widgetGroups(state.display.widgets);
  const { display, workspaces } = state;
  const rail = display.layout === "rail-left" || display.layout === "rail-right";
  const notched = !rail && display.notchHeight > 0 && display.notchWidth > 0;
  const preset = presetValues(display.preset);
  const { wsPlace } = preset;
  const group = rail && preset.group === "tabs" ? "grouped" : preset.group;
  const notchTab = display.layout === "notch-tab";
  const capsuleLayout = display.layout === "capsules" || display.layout === "bottom" || notchTab;
  // A display that moved the Workspaces puts them where it chose; otherwise the
  // look decides whether they lead the left of a top bar.
  const workspacesLeft = !workspacesZone(display.widgets)
    && display.layout === "capsules" && (wsPlace === "left" || (wsPlace === "auto" && !notched));
  // Drawn as a capsule among the others, not in the notch's sleeve.
  const inline = workspacesLeft || groups.left.includes("workspaces") || groups.right.includes("workspaces");
  const split = (notched || (capsuleLayout && preset.extCam)) && !inline;
  const slots = workspaceSlots(workspaces.rows, display.id);
  const workspaceContent = !workspaces.managing || slots.length > 0;
  const visible = limitSlots(slots);
  const overflow = slots.length - visible.length;
  const buttons = visible.map((slot) => (
    <SteadyWorkspaceButton
      key={`workspace:${slot.workspace.name}`}
      slot={slot}
      onSwitch={actions.switchTo}
      onOverview={actions.toggleOverview}
      overviewOpen={panel?.id === "overview"}
    />
  ));
  if (overflow) {
    buttons.push(
      <button key="overflow" type="button" className="bar-slot bar-overflow"
        aria-label={`${overflow} more Workspaces`} aria-haspopup="dialog" aria-expanded={panel?.id === "overview"}
        data-panel-trigger onClick={(event) => actions.toggleOverview(event.currentTarget)}>
        +{overflow}
      </button>,
    );
  }
  const centreWing = display.layout === "centre-wing";
  const [left, right] = splitSlots(buttons, split || centreWing);
  const look = presetStyle(display.preset);
  const glyphs = themeOf(look.data["data-skin"])?.capsuleValues === "hover";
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
  const widget = (id: string) => {
    if (id === "cpu" || id === "memory") {
      return (
        <SystemWidget key={id} kind={id}
          iconOnly={id === "memory" && display.narrow} glyph={glyphs} expanded={panel?.id === id}
          onClick={actions[id]} />
      );
    }
    if (id === "ai") {
      // Only Monolith and Ember trade accounts for a +N cue; the original
      // themes keep every reading they always showed.
      return (
        <AiUsageWidget key={id} expanded={panel?.id === "aiUsage"} glyph={glyphs}
          most={look.data["data-skin"] ? (rail ? 1 : display.narrow ? 2 : 4) : undefined} onClick={actions.aiUsage} />
      );
    }
    if (id === "battery" || id === "volume" || id === "clock") {
      return <DeviceWidget key={id} kind={id} date={glyphs ? "none" : display.narrow || rail || display.shape?.length === "fit" ? "short" : "full"}
        stacked={rail && !glyphs} glyph={glyphs} expanded={panel?.id === id} onOpen={actions[id]} />;
    }
    if (id === "frontApp") {
      return state.frontApp && <FrontAppWidget key={id} app={state.frontApp} iconOnly={display.narrow || rail || glyphs} />;
    }
    if (id !== "workspaces" || !workspaceContent) return null;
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
  const cup = <DisplayAwakeCup key="display-awake" glyph={glyphs} onStop={actions.stopAwake} />;
  const cupBefore = groups.right.includes("battery") ? "battery"
    : groups.right.find((id) => id === "volume" || id === "clock");
  const rightWidgets = cupBefore
    ? groups.right.flatMap((id) => id === cupBefore ? [cup, widget(id)] : [widget(id)])
    : [...groups.right.map(widget), cup];
  const rightIds = cupBefore
    ? groups.right.flatMap((id) => id === cupBefore ? ["cup", id] : [id])
    : [...groups.right, "cup"];
  const capsule = (members: string[], side: string, index: number) => (
    <div key={`${side}:${members.join(",")}`} className={`bar-cap${group === "tabs" ? " bar-tab" : ""}`}
      style={{ "--cap-index": index } as CSSProperties}>
      {members.map((id) => id === "cup" ? cup : widget(id))}
    </div>
  );
  const capsules = (ids: string[], side: string) => capsuleGroups(ids, group).map((members, index) => capsule(members, side, index));
  // One side's capsules, with the Workspaces where the display moved them
  // among the others, each kind still joined into shared capsules.
  const sideCapsules = (ids: string[], side: string) => {
    if (!ids.includes("workspaces")) return capsules(ids, side);
    let index = 0;
    return zoneRuns(ids).flatMap((run) => typeof run === "string"
      ? [widget("workspaces")]
      : capsuleGroups(run, group).map((members) => capsule(members, side, index++)));
  };
  const problem = failure && (
    <span className="bar-error" role="alert" title={failure}><Icon name="warn" /> <span className={rail ? "visually-hidden" : "bar-error-text"}>{failure}</span></span>
  );
  const className = `workspace-bar bar-${display.layout}${notchTab || display.layout === "bottom" ? " bar-capsules" : ""}${rail ? " bar-rail" : ""}${display.narrow ? " bar-narrow" : ""}`;

  const benchFloats = display.shape ? !rail
    : workspacesLeft || centreWing || !groups.centre.includes("workspaces") || !workspaceContent;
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
  const layoutChange = <>
    <LayoutAnnouncement notice={notice.shown} />
    {notice.shown && <LayoutNoticeCard
      key={notice.shown.style}
      notice={notice.shown}
      open={notice.open}
      speed={preset.speed}
      camera={notched ? { width: display.notchWidth, height: display.notchHeight } : { width: 0, height: 0 }}
      blackCentre={!capsuleLayout || preset.sleeve === "black"}
      corner={centreWing ? WING_RADIUS : look.data["data-skin"] === "ember" ? EMBER_NOTICE_CORNER : preset.sleeveR}
      flare={centreWing ? WING_RADIUS : look.data["data-skin"] === "ember" ? 0 : preset.flare}
      fullBar={display.layout === "full"}
    />}
  </>;
  const barFastFlash = !centreWing && !rail && (!workspaceContent || !groups.centre.includes("workspaces")) && bench.fastFlash > 0 ? (
    <span key={bench.fastFlash} className="bar-bench-fast-rim bar-bench-fast-bar" aria-hidden="true" />
  ) : null;

  if (display.shape) {
    const shape = display.shape;
    let capIndex = 0;
    const [halfLeft, halfRight] = splitSlots(buttons, true);
    // One Workspaces capsule, or one half of it either side of the camera.
    const presetWorkspaces = (run: string) => {
      if (!workspaceContent) return null;
      const half = run === "workspaces:left" ? "left" : run === "workspaces:right" ? "right" : null;
      const slots = half === "left" ? halfLeft : half === "right" ? halfRight : [...left, ...right];
      return (
        <nav key={run} data-panel-owner aria-label={half ? `Workspaces, ${half} of the camera` : "Workspaces"} data-half={half ?? undefined}
          className="bar-cap bar-workspaces-capsule bar-preset-workspaces" style={{ "--cap-index": capIndex++ } as CSSProperties}>
          {workspaces.managing ? slots : half !== "right" && <ManagementOff />}
        </nav>
      );
    };
    // A theme draws the bar's failure as a capsule of its own at the end of
    // the bar, so it never sits under or behind the theme's capsules.
    const themedProblem = Boolean(look.data["data-skin"]) && problem;
    const zone = (ids: string[], name: string) => (
      <div className={`bar-preset-zone bar-preset-${name}`} data-panel-owner>
        {zoneRuns(ids).map((run) => typeof run === "string" ? presetWorkspaces(run) : capsuleGroups(run, group).map((members) => (
          <div key={members.join(",")} className="bar-cap" style={{ "--cap-index": capIndex++ } as CSSProperties}>
            {members.map((id) => id === "cup" ? cup : widget(id))}
          </div>
        )))}
        {themedProblem && name === "end" && (
          <div key="problem" className="bar-cap bar-error-cap" style={{ "--cap-index": capIndex++ } as CSSProperties}>{problem}</div>
        )}
      </div>
    );
    // At the top of a notched display each end keeps clear of the camera.
    const atCamera = notched && shape.side === "top";
    // Monolith wraps the camera in its obsidian sleeve, the Workspaces split
    // either side of it, as Nimble's notch does.
    const skin = look.data["data-skin"];
    const island = growsIsland(display);
    const monolith = skin === "monolith";
    const shown = [...shape.start, ...shape.centre, ...shape.end].includes("workspaces");
    const sleeve = atCamera && monolith && shown && workspaceContent;
    // Away from the top of a notched display, Monolith's Workspaces sit in
    // its own tab round the camera, a window of their own.
    const tabbed = monolith && display.notchHeight > 0 && shape.side !== "top";
    // Ember breaks its Workspace segment round the camera, and Halo its
    // Workspaces: half at the end of the left zone, half at the start of the
    // right.
    const broken = atCamera && (skin === "ember" || skin === "halo") && shown;
    const without = (ids: string[]) => ids.filter((id) => id !== "workspaces");
    const zones = withCup(broken ? {
      start: [...without(shape.start), ...without(shape.centre), "workspaces:left"],
      centre: [],
      end: ["workspaces:right", ...without(shape.end)],
    } : sleeve || tabbed ? {
      start: without(shape.start),
      centre: without(shape.centre),
      end: without(shape.end),
    } : shape);
    const [sleeveLeft, sleeveRight] = [halfLeft, halfRight];
    const platform = state.platform ?? "macos";
    // Only macOS draws native glass behind the surface; elsewhere the CSS
    // tint alone has to keep the readings legible over any wallpaper.
    const readable = platform !== "macos" && preset.theme === "glass" && preset.tint < READABLE_TINT;
    const shapeStyle = {
      ...geometry,
      "--preset-thickness": `${shape.thickness}px`,
      "--preset-margin": `${shape.margin}px`,
      "--preset-radius": `${shape.radius}px`,
      ...(sleeve ? { "--sleeve-slots": String(sleeveLeft.length) } : {}),
      ...(readable ? { "--glass-tint": String(READABLE_TINT) } : {}),
    } as CSSProperties;
    return (
      <main ref={barRef} className={`workspace-bar bar-preset bar-${display.layout}${rail ? " bar-rail" : ""}`} style={shapeStyle} data-narrow={display.narrow || undefined}
        data-side={shape.side} data-length={shape.length} data-align={shape.align} data-finish={shape.finish} data-platform={platform}
        data-notch={atCamera || undefined} data-island={island || undefined} data-keyboard={keyboard || undefined} {...look.data}
        data-hover={hovering || undefined} onPointerOver={onPointerMove} onPointerMove={onPointerMove} onPointerLeave={onPointerLeave}>
        {!rail && layoutChange}
        {island && (
          <HaloShape session={panel?.session ?? null} layout={`${shape.side}:${shape.length}:${atCamera}:${display.notchWidth}:${display.notchOffset}`} />
        )}
        {shape.length === "islands"
          ? zones.map(([ids, name]) => <div key={name} className="bar-preset-island" data-zone={name}>{zone(ids, name)}</div>)
          : <div className="bar-preset-surface">{zones.map(([ids, name]) => <Fragment key={name}>{zone(ids, name)}</Fragment>)}</div>}
        {atCamera && display.drawnNotch && <span className="bar-drawn-notch" aria-hidden="true" />}
        {sleeve && (
          <nav data-panel-owner aria-label="Workspaces" className="bar-theme-sleeve">
            <div className="bar-workspace-row">{workspaces.managing ? sleeveLeft : <ManagementOff />}</div>
            <div className="bar-workspace-row">{workspaces.managing && sleeveRight}</div>
          </nav>
        )}
        {!themedProblem && problem}
        {floatingBench}
        {detail}
      </main>
    );
  }
  if (centreWing) {
    return (
      <main ref={barRef} className={className} style={geometry} data-keyboard={keyboard || undefined} {...look.data}
        data-hover={hovering || undefined} onPointerOver={onPointerMove} onPointerMove={onPointerMove} onPointerLeave={onPointerLeave}>
        {layoutChange}
        <Suspense fallback={null}>
          <CentreWing
            leading={<div className="bar-leading">{groups.left.map(widget)}{problem}</div>}
            trailing={<div className="bar-trailing">{rightWidgets}</div>}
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
          {rightWidgets}
        </div>
      </div>
      {floatingBench}
      {detail}
    </main>
  );
}
