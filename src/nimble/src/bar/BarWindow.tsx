import { getCurrentWindow } from "@tauri-apps/api/window";
import { Suspense, lazy, memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import { Icon } from "../app/icons";
import { HostContext, type Host } from "../app/platform";
import { BAR_FOCUS_EVENT, BAR_PARKED_EVENT, BAR_POINTER_LEFT_EVENT, BAR_RESIGNED_EVENT, BAR_STATE_EVENT, BAR_WING_FOLD_EVENT, barFocusPass, barOpenBenches, barPanelClose, barPanelOpen, barPanelPin, barRelease, barTabPlace, barSetWorkspaceLayout, barState, barSwitchWorkspace, type BarFocusStart, type BarPanelId, type BarState } from "./api";
import { NotchBenchProgress } from "./bench/NotchBenchProgress";
import { useBenchNotch } from "./bench/useBenchNotch";
import { LayoutAnnouncement, LayoutNoticeCard } from "./notice/LayoutNoticeCard";
import { useLayoutNotice } from "./notice/useLayoutNotice";
import { stopDisplayAwake } from "./device/api";
import { DeviceWidget } from "./device/DeviceWidget";
import { DeviceReadings } from "./device/deviceReadings";
import { DisplayAwakeCup } from "./device/DisplayAwake";
import { DeviceReadingsContext, useDeviceSubscription } from "./device/useDeviceReading";
import { FrontAppWidget } from "./front-app/FrontAppWidget";
import { moveFocus, stepsOut } from "./keyboard";
import { AiUsageReadings, AiUsageWidget } from "./ai-usage/AiUsageWidget";
import { SystemReadings, SystemWidget } from "./system/SystemWidget";
import { ManagementOff, WorkspaceButton, type WorkspaceButtonProps } from "./WorkspaceButtons";
import { limitSlots, sameSlot, splitSlots, workspaceSlots } from "./workspaces";
import { keepUnchanged } from "./keepUnchanged";
import { widgetGroups } from "./widgets";
import { capsuleGroups } from "./capsules";
import { capsuleRow, presetValues } from "./preset";
import { presetStyle } from "./presetStyle";
import { useGlass } from "./glass";
import { closeIntoCapsule, useMarkerGlide } from "./barMotion";
import { HOVER_CLOSE_MS, HOVER_OPEN_MS, HOVER_SWITCH_MS, hoverPanel } from "./hover";
import "./bar.css";
import "./motion.css";

const loadPanelHost = () => import("./panels/PanelHost");
const PanelHost = lazy(loadPanelHost);
const CentreWing = lazy(() => import("./centre-wing/CentreWing").then(({ CentreWing }) => ({ default: CentreWing })));

function preloadPanel(id: BarPanelId) {
  void loadPanelHost();
  if (id === "overview") void import("./panels/Overview");
  else if (id === "cpu" || id === "memory") void import("./system/SystemPanel");
  else if (id === "aiUsage") void import("./ai-usage/AiUsagePanel");
  else void import("./device/DevicePanel");
}

const WING_RADIUS = 11;
const WIDGET_STOPS = ".bar-system-reading, .bar-ai-reading, .bar-device-widget, .bar-device-cup, .bar-bench-details";
const FOCUS_STOPS = `nav .bar-slot, ${WIDGET_STOPS}`;

export default function BarWindow() {
  return <Bar />;
}

function DeviceProvider({ enabled = true, children }: { enabled?: boolean; children: ReactNode }) {
  const [readings] = useState(() => new DeviceReadings());
  useDeviceSubscription(readings, enabled);
  return <DeviceReadingsContext.Provider value={readings}>{children}</DeviceReadingsContext.Provider>;
}

const SteadyWorkspaceButton = memo(function SteadyWorkspaceButton(props: WorkspaceButtonProps) {
  return <WorkspaceButton {...props} />;
}, (previous, next) => sameSlot(previous.slot, next.slot)
  && previous.overviewOpen === next.overviewOpen
  && previous.onSwitch === next.onSwitch
  && previous.onOverview === next.onOverview);

function settled(current: BarState | null, snapshot: BarState): BarState {
  if (!current) return snapshot;
  return {
    ...snapshot,
    display: keepUnchanged(current.display, snapshot.display),
    workspaces: keepUnchanged(current.workspaces, snapshot.workspaces),
    frontApp: keepUnchanged(current.frontApp, snapshot.frontApp),
  };
}

interface BarActions {
  togglePanel: (id: BarPanelId, trigger: HTMLButtonElement) => void;
  toggleOverview: (trigger: HTMLButtonElement) => void;
  switchTo: (name: string) => void;
  stopAwake: () => void;
}

function useSteadyActions(latest: BarActions) {
  const actions = useRef(latest);
  useLayoutEffect(() => {
    actions.current = latest;
  });
  return useMemo(() => ({
    cpu: (event: React.MouseEvent<HTMLButtonElement>) => actions.current.togglePanel("cpu", event.currentTarget),
    memory: (event: React.MouseEvent<HTMLButtonElement>) => actions.current.togglePanel("memory", event.currentTarget),
    aiUsage: (event: React.MouseEvent<HTMLButtonElement>) => actions.current.togglePanel("aiUsage", event.currentTarget),
    battery: (trigger: HTMLButtonElement) => actions.current.togglePanel("battery", trigger),
    volume: (trigger: HTMLButtonElement) => actions.current.togglePanel("volume", trigger),
    clock: (trigger: HTMLButtonElement) => actions.current.togglePanel("clock", trigger),
    toggleOverview: (trigger: HTMLButtonElement) => actions.current.toggleOverview(trigger),
    switchTo: (name: string) => actions.current.switchTo(name),
    stopAwake: () => actions.current.stopAwake(),
  }), []);
}

function Bar() {
  const [state, setState] = useState<BarState | null>(null);
  const [fold, setFold] = useState<number | null>(null);
  const [parked, setParked] = useState(false);
  const [failed, setFailed] = useState<{ message: string; workspace: string | null } | null>(null);
  const [keyboard, setKeyboard] = useState(false);
  const passing = useRef(false);
  const bar = useRef<HTMLElement>(null);
  const [focusLayout, setFocusLayout] = useState(false);
  const [panelTrigger, setPanelTrigger] = useState<HTMLButtonElement | null>(null);
  const panel = state?.panel;
  const active = presetValues(state?.display.preset);
  const currentName = state?.workspaces.rows.find((row) => row.showing && row.displayId === state.display.id)?.name ?? null;
  const failure = failed?.workspace === currentName ? failed.message : null;
  const capsuleMotion = state?.display.layout === "capsules" || state?.display.layout === "notch-tab";
  const paired = state?.display.layout === "notch-tab" || state?.display.layout === "rail-left" || state?.display.layout === "rail-right";
  const panelSession = panel?.session ?? null;
  const [pointerSession, setPointerSession] = useState<number | null | undefined>(undefined);
  const hovering = pointerSession === panelSession;
  const changingPanel = useRef(false);
  const leaveForHoverRef = useRef(() => {});
  const cancelHoverRef = useRef(() => {});
  const openPanel = useRef(panel);
  const openedByHover = useRef(false);
  const opening = useRef<{ id: BarPanelId; hover: boolean; opened: Promise<unknown> } | null>(null);
  const hoverTimer = useRef<{ key: string; timer: number } | null>(null);
  const cancelHover = () => {
    if (hoverTimer.current) window.clearTimeout(hoverTimer.current.timer);
    hoverTimer.current = null;
  };
  const scheduleHover = (key: string, delay: number, action: () => void) => {
    if (hoverTimer.current?.key === key) return;
    cancelHover();
    hoverTimer.current = { key, timer: window.setTimeout(() => { hoverTimer.current = null; action(); }, delay) };
  };
  const open = (id: BarPanelId, hover: boolean) => {
    const opened = hover ? barPanelOpen(id, true) : barPanelOpen(id);
    opening.current = { id, hover, opened };
    return opened.finally(() => { opening.current = null; });
  };
  const openOnHover = (id: BarPanelId, trigger: HTMLButtonElement) => {
    if (!trigger.isConnected || openPanel.current?.id === id) return;
    if (changingPanel.current) {
      scheduleHover(`open:${id}`, 50, () => openOnHover(id, trigger));
      return;
    }
    openedByHover.current = true;
    preloadPanel(id);
    setPanelTrigger(trigger);
    changePanel(() => open(id, true));
  };
  const closeOnLeave = () => {
    if (!openedByHover.current || !openPanel.current) return;
    if (changingPanel.current) {
      scheduleHover("close", 50, closeOnLeave);
      return;
    }
    openedByHover.current = false;
    changePanel(closeFromBar);
  };
  const leaveForHover = () => {
    if (openedByHover.current && openPanel.current) scheduleHover("close", HOVER_CLOSE_MS, closeOnLeave);
    else cancelHover();
  };
  const hoverMoved = (target: EventTarget | null) => {
    if (keyboard) return;
    if (target instanceof Element && target.closest(".bar-panel")) {
      cancelHover();
      return;
    }
    const reading = hoverPanel(target);
    const open = openPanel.current;
    if (!reading) {
      leaveForHover();
      return;
    }
    if (open?.id === reading.id) cancelHover();
    else if (open?.id !== "overview") {
      scheduleHover(`open:${reading.id}`, open ? HOVER_SWITCH_MS : HOVER_OPEN_MS, () => openOnHover(reading.id, reading.trigger));
    }
  };
  useLayoutEffect(() => {
    openPanel.current = panel;
    leaveForHoverRef.current = leaveForHover;
    cancelHoverRef.current = cancelHover;
  });
  const pointerMoved = (event: React.PointerEvent) => {
    if (!hovering) setPointerSession(panelSession);
    if (!event.buttons) hoverMoved(event.target);
  };
  const pointerLeft = () => {
    setPointerSession(undefined);
    leaveForHover();
  };
  const run = (action: Promise<unknown>) => {
    setFailed(null);
    void action.catch((error: unknown) => setFailed({ message: String(error), workspace: currentName }));
  };
  const changePanel = (action: () => Promise<unknown>) => {
    if (changingPanel.current) return;
    changingPanel.current = true;
    run(action().finally(() => { changingPanel.current = false; }));
  };
  const closeFromBar = () => {
    const shrinking = capsuleMotion ? closeIntoCapsule(bar.current, active.speed) : null;
    return shrinking ? shrinking.then(barPanelClose) : barPanelClose();
  };
  const closePanel = () => changePanel(closeFromBar);
  const closePanelToTrigger = () => {
    const trigger = panelTrigger;
    const close = () => closeFromBar().then(() => {
      if (trigger?.isConnected) trigger.focus({ preventScroll: true });
    });
    if (opening.current) run(opening.current.opened.then(close));
    else changePanel(close);
  };
  const togglePanel = (id: BarPanelId, trigger: HTMLButtonElement) => {
    cancelHover();
    if (opening.current?.hover && opening.current.id === id) {
      openedByHover.current = false;
      run(opening.current.opened.then(barPanelPin));
      return;
    }
    if (panel?.id === id && openedByHover.current) {
      openedByHover.current = false;
      run(barPanelPin());
      return;
    }
    openedByHover.current = false;
    changePanel(() => {
      if (panel?.id === id) return closeFromBar();
      preloadPanel(id);
      setPanelTrigger(trigger);
      return open(id, false);
    });
  };
  const toggleOverview = (trigger: HTMLButtonElement) => {
    setFocusLayout(false);
    togglePanel("overview", trigger);
  };
  const switchTo = (name: string) => run(barSwitchWorkspace(name));
  const steady = useSteadyActions({ togglePanel, toggleOverview, switchTo, stopAwake: () => run(stopDisplayAwake()) });

  const switchFromOverview = (name: string) => changePanel(async () => {
    await barPanelClose();
    await barSwitchWorkspace(name);
  });

  const stops = (includeWidgets: boolean) => Array.from(bar.current?.querySelectorAll<HTMLButtonElement>(
    includeWidgets ? FOCUS_STOPS : "nav .bar-slot, .bar-bench-details",
  ) ?? []).filter((button) => !button.closest("[inert]"));
  const leave = () => {
    setKeyboard(false);
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    if (!passing.current) void barRelease().catch(() => {});
  };
  const onKeyDown = (event: globalThis.KeyboardEvent) => {
    if (!keyboard && !panel && !opening.current) return;
    if (event.key === "Escape") {
      event.preventDefault();
      if (panel || opening.current) closePanelToTrigger();
      else leave();
      return;
    }
    if (panel) return;
    const active = document.activeElement;
    const includeWidgets = event.key === "Tab" || Boolean(active?.matches(WIDGET_STOPS));
    const buttons = stops(includeWidgets);
    const index = buttons.findIndex((button) => button === active);
    if (event.key === "Enter" || event.key === " ") {
      if (index >= 0) {
        event.preventDefault();
        buttons[index].click();
        if (!buttons[index].hasAttribute("data-panel-trigger")) leave();
      }
      return;
    }
    const next = moveFocus(index, buttons.length, event.key, event.shiftKey);
    const out = paired && includeWidgets ? stepsOut(index, buttons.length, event.key, event.shiftKey) : null;
    if (out) {
      event.preventDefault();
      passing.current = true;
      void barFocusPass(out === "first").catch(() => false).then((passed) => {
        if (passed) {
          leave();
          return;
        }
        passing.current = false;
        if (next !== null) buttons[next]?.focus();
      });
      return;
    }
    if (next !== null) {
      event.preventDefault();
      buttons[next].focus();
    }
  };

  useEffect(() => {
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  });

  useEffect(() => {
    const press = () => cancelHoverRef.current();
    document.addEventListener("pointerdown", press);
    return () => document.removeEventListener("pointerdown", press);
  }, []);

  useEffect(() => {
    if (!panel) return;
    const onPointerDown = (event: PointerEvent) => {
      if (event.target instanceof Element && !event.target.closest(".bar-panel, [data-panel-trigger], .bar-device-cup")) {
        closePanel();
      }
    };
    document.addEventListener("pointerdown", onPointerDown);
    return () => document.removeEventListener("pointerdown", onPointerDown);
  });

  useEffect(() => {
    if (!panel) openedByHover.current = false;
  }, [panel]);

  const isNotchTab = state?.display.layout === "notch-tab";
  useEffect(() => {
    const tab = isNotchTab ? bar.current?.querySelector<HTMLElement>('nav[aria-label="Workspaces"]') : null;
    if (!tab || typeof ResizeObserver !== "function") return;
    let sent = "";
    const report = () => {
      const rect = tab.getBoundingClientRect();
      const next = `${rect.left},${rect.width},${rect.bottom}`;
      if (rect.width <= 0 || next === sent) return;
      sent = next;
      void barTabPlace(rect.left, rect.width, rect.bottom).catch(() => {});
    };
    report();
    const observer = new ResizeObserver(report);
    observer.observe(tab);
    return () => observer.disconnect();
  }, [isNotchTab, state?.revision]);

  useEffect(() => {
    const left = getCurrentWindow().listen(BAR_POINTER_LEFT_EVENT, () => leaveForHoverRef.current());
    return () => {
      cancelHoverRef.current();
      void left.then((unlisten) => unlisten()).catch(() => {});
    };
  }, []);

  useEffect(() => {
    if (!keyboard) return;
    window.addEventListener("blur", leave);
    return () => window.removeEventListener("blur", leave);
  }, [keyboard]);

  useEffect(() => {
    let disposed = false;
    const update = (snapshot: BarState) => {
      if (!disposed) {
        setParked(false);
        setState((current) => !current || snapshot.revision > current.revision ? settled(current, snapshot) : current);
      }
    };
    const subscription = getCurrentWindow().listen<BarState>(BAR_STATE_EVENT, ({ payload }) => update(payload));
    const focus = getCurrentWindow().listen<BarFocusStart | null>(BAR_FOCUS_EVENT, ({ payload }) => {
      if (disposed) return;
      passing.current = false;
      setKeyboard(true);
      if (payload === "layout") {
        const trigger = bar.current?.querySelector<HTMLButtonElement>(".bar-workspace[aria-current]");
        if (!trigger) return;
        if (openPanel.current?.id !== "overview") trigger.click();
        setFocusLayout(true);
        bar.current?.querySelector<HTMLButtonElement>(".bar-overview-layout-options [aria-pressed='true']")?.focus();
        return;
      }
      if (document.activeElement?.closest(".bar-panel")) return;
      const buttons = stops(true);
      const start = payload === "first" ? buttons[0]
        : payload === "last" ? buttons[buttons.length - 1]
        : buttons.find((button) => button.hasAttribute("aria-current")) ?? buttons[0];
      start?.focus();
    });
    const resigned = getCurrentWindow().listen(BAR_RESIGNED_EVENT, () => {
      if (disposed) return;
      setKeyboard(false);
      if (document.activeElement instanceof HTMLElement && document.activeElement.matches(".bar-slot")) {
        document.activeElement.blur();
      }
    });
    const parking = getCurrentWindow().listen(BAR_PARKED_EVENT, () => { if (!disposed) setParked(true); });
    const folding = getCurrentWindow().listen<number>(BAR_WING_FOLD_EVENT, ({ payload }) => {
      if (!disposed) setFold(payload);
    });
    void Promise.all([subscription, folding, parking]).then(() => disposed ? undefined : barState().then(update)).catch(() => {});
    return () => {
      disposed = true;
      void subscription.then((unlisten) => unlisten()).catch(() => {});
      void focus.then((unlisten) => unlisten()).catch(() => {});
      void resigned.then((unlisten) => unlisten()).catch(() => {});
      void folding.then((unlisten) => unlisten()).catch(() => {});
      void parking.then((unlisten) => unlisten()).catch(() => {});
    };
  }, []);

  useGlass(bar, active.theme, active.sleeve, state && !parked ? `${state.display.layout}:${state.display.id}` : null);
  useMarkerGlide(bar, currentName, capsuleMotion, active.speed, active.sweep);

  const [isTabWindow] = useState(() => getCurrentWindow().label.endsWith("-tab"));
  const activeState = state && !parked ? state : null;
  const activeRail = activeState?.display.layout === "rail-left" || activeState?.display.layout === "rail-right";
  const benchNotch = useBenchNotch(
    activeState ? (activeState.bench ?? null) : undefined,
    Boolean(activeState) && !activeRail,
    Boolean(panel),
    active.speed,
  );
  const layoutNotice = useLayoutNotice({
    ready: Boolean(activeState) && !activeRail,
    benchShown: Boolean(benchNotch.shown),
    panelOpen: Boolean(panel),
    speed: active.speed,
  });
  const openBenchDetails = () => {
    const profileId = benchNotch.shown?.profileId;
    benchNotch.closeNow();
    run(barOpenBenches(profileId));
  };
  const groups = activeState ? widgetGroups(activeState.display.widgets) : null;
  const activeWidgets = groups ? [...groups.left, ...groups.centre, ...groups.right] : [];
  const activeNotchTab = activeState?.display.layout === "notch-tab";
  const needsDevice = !parked && (activeState ? !activeNotchTab : !isTabWindow);
  const needsSystem = !parked && (activeState
    ? (!activeNotchTab && (
      activeWidgets.includes("cpu")
      || activeWidgets.includes("memory")
      || panel?.id === "cpu"
      || panel?.id === "memory"
    ))
    : !isTabWindow);
  const needsAi = Boolean(activeState && !activeNotchTab && (
    activeWidgets.includes("ai")
    || panel?.id === "aiUsage"
  ));

  const platform = state?.platform ?? "macos";
  const host = useMemo<Host>(() => ({ platform, wayland: false }), [platform]);

  let content: ReactNode = null;
  if (activeState && groups) {
    const { display, workspaces } = activeState;
    const rail = display.layout === "rail-left" || display.layout === "rail-right";
    const notched = !rail && display.notchHeight > 0 && display.notchWidth > 0;
    const preset = presetValues(display.preset);
    const { wsPlace } = preset;
    const group = rail && preset.group === "tabs" ? "grouped" : preset.group;
    const notchTab = display.layout === "notch-tab";
    const capsuleLayout = display.layout === "capsules" || display.layout === "bottom" || notchTab;
    const workspacesLeft = display.layout === "capsules" && (wsPlace === "left" || (wsPlace === "auto" && !notched));
    const split = (notched || (capsuleLayout && preset.extCam)) && !workspacesLeft;
    const slots = workspaceSlots(workspaces.rows, display.id);
    const workspaceContent = !workspaces.managing || slots.length > 0;
    const visible = limitSlots(slots);
    const overflow = slots.length - visible.length;
    const buttons = visible.map((slot) => (
      <SteadyWorkspaceButton
        key={`workspace:${slot.workspace.name}`}
        slot={slot}
        onSwitch={steady.switchTo}
        onOverview={steady.toggleOverview}
        overviewOpen={panel?.id === "overview"}
      />
    ));
    if (overflow) {
      buttons.push(
        <button key="overflow" type="button" className="bar-slot bar-overflow"
          aria-label={`${overflow} more Workspaces`} aria-haspopup="dialog" aria-expanded={panel?.id === "overview"}
          data-panel-trigger onClick={(event) => toggleOverview(event.currentTarget)}>
          +{overflow}
        </button>,
      );
    }
    const centreWing = display.layout === "centre-wing";
    const [left, right] = splitSlots(buttons, split || centreWing);
    const look = presetStyle(display.preset);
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
            iconOnly={id === "memory" && display.narrow} expanded={panel?.id === id}
            onClick={steady[id]} />
        );
      }
      if (id === "ai") {
        return (
          <AiUsageWidget key={id} expanded={panel?.id === "aiUsage"}
            onClick={steady.aiUsage} />
        );
      }
      if (id === "battery" || id === "volume" || id === "clock") {
        return <DeviceWidget key={id} kind={id} showDate={!display.narrow && !rail} stacked={rail}
          expanded={panel?.id === id} onOpen={steady[id]} />;
      }
      if (id === "frontApp") {
        return activeState.frontApp && <FrontAppWidget key={id} app={activeState.frontApp} iconOnly={display.narrow || rail} />;
      }
      if (id !== "workspaces" || !workspaceContent) return null;
      const benchInCentre = !workspacesLeft && Boolean(benchNotch.shown);
      const benchOpen = benchInCentre && benchNotch.open;
      return (
        <nav key={id} data-panel-owner aria-label="Workspaces"
          data-bench={benchOpen ? "open" : undefined}
          data-bench-fast={benchNotch.fastFlash > 0 || undefined}
          className={workspacesLeft ? "bar-cap bar-workspaces-capsule" : `bar-centre${split ? " bar-split" : ""}`}>
          <div className="bar-workspace-row" inert={benchOpen || undefined}>
            {workspaces.managing ? left : <ManagementOff />}
          </div>
          {split && <div className="bar-workspace-row" inert={benchOpen || undefined}>{workspaces.managing && right}</div>}
          {benchInCentre && benchNotch.shown && (
            <NotchBenchProgress
              bench={benchNotch.shown}
              open={benchNotch.open}
              nodeRef={benchNotch.nodeRef}
              onPointerEnter={benchNotch.onPointerEnter}
              onPointerLeave={benchNotch.onPointerLeave}
              onFocus={benchNotch.onFocus}
              onBlur={benchNotch.onBlur}
              onOpenDetails={openBenchDetails}
            />
          )}
          {benchNotch.fastFlash > 0 && (
            <span key={benchNotch.fastFlash} className="bar-bench-fast-rim" aria-hidden="true" />
          )}
          {capsuleLayout && !workspacesLeft && preset.sweep && <span className="bar-sweep" aria-hidden="true"><i /></span>}
        </nav>
      );
    };
    const cup = <DisplayAwakeCup key="display-awake" onStop={steady.stopAwake} />;
    const cupBefore = groups.right.includes("battery") ? "battery"
      : groups.right.find((id) => id === "volume" || id === "clock");
    const rightWidgets = cupBefore
      ? groups.right.flatMap((id) => id === cupBefore ? [cup, widget(id)] : [widget(id)])
      : [...groups.right.map(widget), cup];
    const rightIds = cupBefore
      ? groups.right.flatMap((id) => id === cupBefore ? ["cup", id] : [id])
      : [...groups.right, "cup"];
    const capsules = (ids: string[], side: string) => capsuleGroups(ids, group).map((members, index) => (
      <div key={`${side}:${members.join(",")}`} className={`bar-cap${group === "tabs" ? " bar-tab" : ""}`}
        style={{ "--cap-index": index } as CSSProperties}>
        {members.map((id) => id === "cup" ? cup : widget(id))}
      </div>
    ));
    const problem = failure && (
      <span className="bar-error" role="alert" title={failure}><Icon name="warn" /> {rail ? <span className="visually-hidden">{failure}</span> : failure}</span>
    );
    const className = `workspace-bar bar-${display.layout}${notchTab || display.layout === "bottom" ? " bar-capsules" : ""}${rail ? " bar-rail" : ""}${display.narrow ? " bar-narrow" : ""}`;

    const detail = panel && (panel.id !== "overview" || workspaces.managing) && (
      <Suspense fallback={null}>
        <PanelHost
          key={panel.session}
          panel={panel}
          displayId={display.id}
          platform={activeState.platform ?? "macos"}
          layout={display.layout}
          trigger={panelTrigger}
          onSwitch={switchFromOverview}
          onLayout={(name, layout) => run(barSetWorkspaceLayout(name, layout))}
          focusLayout={focusLayout}
        />
      </Suspense>
    );

    const floatingBench = (workspacesLeft || centreWing || !groups.centre.includes("workspaces") || !workspaceContent) && benchNotch.shown ? (
      <div className="bar-bench-floating">
        <NotchBenchProgress
          bench={benchNotch.shown}
          open={benchNotch.open}
          nodeRef={benchNotch.nodeRef}
          onPointerEnter={benchNotch.onPointerEnter}
          onPointerLeave={benchNotch.onPointerLeave}
          onFocus={benchNotch.onFocus}
          onBlur={benchNotch.onBlur}
          onOpenDetails={openBenchDetails}
        />
      </div>
    ) : null;
    const layoutChange = <>
      <LayoutAnnouncement notice={layoutNotice.shown} />
      {layoutNotice.shown && <LayoutNoticeCard
        key={layoutNotice.shown.style}
        notice={layoutNotice.shown}
        open={layoutNotice.open}
        speed={preset.speed}
        camera={notched ? { width: display.notchWidth, height: display.notchHeight } : { width: 0, height: 0 }}
        blackCentre={!capsuleLayout || preset.sleeve === "black"}
        corner={centreWing ? WING_RADIUS : preset.sleeveR}
        flare={centreWing ? WING_RADIUS : preset.flare}
        fullBar={display.layout === "full"}
      />}
    </>;
    const barFastFlash = !centreWing && !rail && (!workspaceContent || !groups.centre.includes("workspaces")) && benchNotch.fastFlash > 0 ? (
      <span key={benchNotch.fastFlash} className="bar-bench-fast-rim bar-bench-fast-bar" aria-hidden="true" />
    ) : null;

    if (display.shape) {
      const shape = display.shape;
      const zone = (ids: string[], name: string) => (
        <div className={`bar-preset-zone bar-preset-${name}`} data-panel-owner>
          {ids.map((id) => id === "workspaces" ? presetWorkspaces(id) : widget(id))}
        </div>
      );
      const presetWorkspaces = (id: string) => workspaceContent && (
        <nav key={id} data-panel-owner aria-label="Workspaces" className="bar-preset-workspaces">
          {workspaces.managing ? [...left, ...right] : <ManagementOff />}
        </nav>
      );
      const zones = [zone(shape.start, "start"), zone(shape.centre, "centre"), zone(shape.end, "end")];
      const shapeStyle = {
        ...geometry,
        "--preset-thickness": `${shape.thickness}px`,
        "--preset-margin": `${shape.margin}px`,
        "--preset-radius": `${shape.radius}px`,
      } as CSSProperties;
      content = (
        <main ref={bar} className={`workspace-bar bar-preset bar-${display.layout}${rail ? " bar-rail" : ""}`} style={shapeStyle}
          data-side={shape.side} data-length={shape.length} data-align={shape.align} data-finish={shape.finish}
          data-keyboard={keyboard || undefined} {...look.data}
          data-hover={hovering || undefined} onPointerMove={pointerMoved} onPointerLeave={pointerLeft}>
          {!rail && layoutChange}
          {shape.length === "islands"
            ? zones.map((group, index) => <div key={index} className="bar-preset-island">{group}</div>)
            : <div className="bar-preset-surface">{zones}</div>}
          {problem}
          {floatingBench}
          {detail}
        </main>
      );
    } else if (centreWing) {
      content = (
        <main ref={bar} className={className} style={geometry} data-keyboard={keyboard || undefined} {...look.data}
          data-hover={hovering || undefined} onPointerMove={pointerMoved} onPointerLeave={pointerLeft}>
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
              presentation={activeState.wing}
              fold={fold}
              fastFlash={benchNotch.fastFlash}
            />
          </Suspense>
          {floatingBench}
          {detail}
        </main>
      );
    } else if (rail) {
      content = (
        <main ref={bar} className={className} style={geometry} data-keyboard={keyboard || undefined} {...look.data}
          data-hover={hovering || undefined} onPointerMove={pointerMoved} onPointerLeave={pointerLeft}>
          <div className="bar-rail-top" data-panel-owner>
            {capsules(groups.left, "left")}
          </div>
          <hr className="bar-divider" />
          <div className="bar-rail-middle">{groups.centre.filter((id) => id !== "workspaces").map(widget)}</div>
          <div className="bar-rail-bottom" data-panel-owner>
            {problem}
            {capsules(rightIds, "right")}
          </div>
          {detail}
        </main>
      );
    } else if (notchTab) {
      content = (
        <main ref={bar} className={className} style={geometry} data-keyboard={keyboard || undefined} {...look.data}
          data-hover={hovering || undefined} onPointerMove={pointerMoved} onPointerLeave={pointerLeft}>
          {layoutChange}
          {groups.centre.filter((id) => id === "workspaces").map(widget)}
          {barFastFlash}
          {floatingBench}
          {problem}
          {detail}
        </main>
      );
    } else if (display.layout === "capsules" || display.layout === "bottom") {
      content = (
        <main ref={bar} className={className} style={geometry} data-keyboard={keyboard || undefined} {...look.data}
          data-hover={hovering || undefined} onPointerMove={pointerMoved} onPointerLeave={pointerLeft}>
          {layoutChange}
          <div className="bar-leading" data-panel-owner>
            {workspacesLeft && groups.centre.map(widget)}
            {capsules(groups.left, "left")}
            {problem}
          </div>
          {!workspacesLeft && groups.centre.map(widget)}
          {barFastFlash}
          <div className="bar-trailing-track">
            <div className="bar-trailing" data-panel-owner>{capsules(rightIds, "right")}</div>
          </div>
          {floatingBench}
          {detail}
        </main>
      );
    } else {
      content = (
        <main ref={bar} className={className} style={geometry} data-keyboard={keyboard || undefined} {...look.data}
          data-hover={hovering || undefined} onPointerMove={pointerMoved} onPointerLeave={pointerLeft}>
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
  }

  return (
    <HostContext value={host}>
      <DeviceProvider enabled={needsDevice}>
        <SystemReadings enabled={needsSystem}>
          <AiUsageReadings enabled={needsAi}>
            {content}
          </AiUsageReadings>
        </SystemReadings>
      </DeviceProvider>
    </HostContext>
  );
}
