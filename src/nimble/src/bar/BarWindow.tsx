import { getCurrentWindow } from "@tauri-apps/api/window";
import { Suspense, createContext, lazy, memo, useCallback, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import { HostContext, type Host } from "../app/platform";
import { BarFace, type BarFaceActions } from "./BarFace";
import { BAR_FOCUS_EVENT, BAR_PARKED_EVENT, BAR_POINTER_EVENT, BAR_POINTER_LEFT_EVENT, BAR_RESIGNED_EVENT, BAR_STATE_EVENT, BAR_WHEEL_EVENT, barFocusPass, barOpenBenches, barPanelClose, barPanelOpen, barPanelPin, barRelease, barSetWorkspaceLayout, barState, barSwitchWorkspace, type BarFocusStart, type BarFrontApp, type BarPanelId, type BarState } from "./api";
import { isTerminal } from "./bench/benchProgress";
import { useBenchNotch } from "./bench/useBenchNotch";
import { useLayoutNotice } from "./notice/useLayoutNotice";
import { stopDisplayAwake } from "./device/api";
import { DeviceReadings } from "./device/deviceReadings";
import { DeviceReadingsContext, useDeviceSubscription } from "./device/useDeviceReading";
import { moveFocus, stepsOut } from "./keyboard";
import { AiUsageReadings } from "./ai-usage/AiUsageWidget";
import { BluetoothReadings } from "./bluetooth/BluetoothWidget";
import { NetworkReadings } from "./network/NetworkWidget";
import { TeamsReadings } from "./teams/TeamsWidget";
import { GithubReadings } from "./github/GithubWidget";
import { SystemReadings } from "./system/SystemWidget";
import { keepUnchanged } from "../app/keepUnchanged";
import { widgetGroups } from "./widgets";
import { presetValues } from "./preset";
import { themeOf } from "./themes/themes";
import { useGlass } from "./glass";
import { closeIntoCapsule, LEAVING, useWorkspaceSwitch } from "./barMotion";
import { growsIsland, islandOf } from "./island";
import { partsKey, useDrawnParts } from "./parts";
import { useNativeTooltips } from "./tooltips";
import { HOVER_CLOSE_MS, HOVER_OPEN_MS, HOVER_SWITCH_MS, hoverPanel, markPointed, panelTriggerFor } from "./hover";
import "./bar.css";
import "./themes/styles";
import "./motion.css";
import "./effects/nimble.css";
import "./effects/quiet.css";
import "./effects/slide.css";
import "./effects/rise.css";
import "./effects/spread.css";
import "./effects/morph.css";
import "./effects/snap.css";

const loadPanelHost = () => import("./panels/PanelHost");
const PanelHost = lazy(loadPanelHost);

function preloadPanel(id: BarPanelId) {
  void loadPanelHost();
  if (id === "overview") void import("./panels/Overview");
  else if (id === "cpu" || id === "memory") void import("./system/SystemPanel");
  else if (id === "aiUsage") void import("./ai-usage/AiUsagePanel");
  else if (id === "network") void import("./network/NetworkPanel");
  else if (id === "bluetooth") void import("./bluetooth/BluetoothPanel");
  else if (id === "teams") void import("./teams/TeamsPanel");
  else if (id === "github") void import("./github/GithubPanel");
  else void import("./device/DevicePanel");
}

const WIDGET_STOPS = ".bar-system-reading, .bar-ai-reading, .bar-device-widget, .bar-device-cup, .bench-details";
const FOCUS_STOPS = `nav .bar-slot, ${WIDGET_STOPS}`;

function arrowsFree(active: Element | null) {
  return !active || active === document.body || active.matches("[data-panel-trigger], .bar-panel-title");
}

export default function BarWindow() {
  return <Bar />;
}

function DeviceProvider({ enabled = true, children }: { enabled?: boolean; children: ReactNode }) {
  const [readings] = useState(() => new DeviceReadings());
  useDeviceSubscription(readings, enabled);
  return <DeviceReadingsContext.Provider value={readings}>{children}</DeviceReadingsContext.Provider>;
}

const DrawnFace = createContext<ReactNode>(null);

function Face() {
  return useContext(DrawnFace);
}

const SteadyBarFace = memo(BarFace);

const BarReadings = memo(function BarReadings({ platform, device, system, ai, network, bluetooth, teams, github }: {
  platform: Host["platform"];
  device: boolean;
  system: boolean;
  ai: boolean;
  network: boolean;
  bluetooth: boolean;
  teams: boolean;
  github: boolean;
}) {
  const host = useMemo<Host>(() => ({ platform, wayland: false }), [platform]);
  return (
    <HostContext value={host}>
      <DeviceProvider enabled={device}>
        <SystemReadings enabled={system}>
          <AiUsageReadings enabled={ai}>
            <NetworkReadings enabled={network}>
              <BluetoothReadings enabled={bluetooth}>
                <TeamsReadings enabled={teams}>
                  <GithubReadings enabled={github}>
                    <Face />
                  </GithubReadings>
                </TeamsReadings>
              </BluetoothReadings>
            </NetworkReadings>
          </AiUsageReadings>
        </SystemReadings>
      </DeviceProvider>
    </HostContext>
  );
});

function sameApp(one: BarFrontApp, other: BarFrontApp) {
  return one.pid === other.pid && one.name === other.name && one.bundleId === other.bundleId;
}

function withKnownIcon(known: BarFrontApp | null, app: BarFrontApp | null): BarFrontApp | null {
  if (!app || app.icon !== undefined || !known || known.icon === undefined || !sameApp(known, app)) return app;
  return { ...app, icon: known.icon };
}

function settled(current: BarState | null, snapshot: BarState): BarState {
  if (!current) return snapshot;
  return {
    ...snapshot,
    display: keepUnchanged(current.display, snapshot.display),
    workspaces: keepUnchanged(current.workspaces, snapshot.workspaces),
    frontApp: keepUnchanged(current.frontApp, withKnownIcon(current.frontApp, snapshot.frontApp)),
  };
}

function advanced(current: BarState | null, snapshot: BarState): BarState {
  if (!current || snapshot.revision > current.revision) return settled(current, snapshot);
  if (snapshot.revision < current.revision) return current;
  const frontApp = withKnownIcon(snapshot.frontApp, current.frontApp);
  return frontApp === current.frontApp ? current : { ...current, frontApp };
}

interface BarActions {
  togglePanel: (id: BarPanelId, trigger: HTMLButtonElement, pointer?: boolean) => void;
  toggleOverview: (trigger: HTMLButtonElement) => void;
  switchTo: (name: string) => void;
  stopAwake: () => void;
}

function useSteadyActions(latest: BarActions): BarFaceActions {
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
    network: (trigger: HTMLButtonElement) => actions.current.togglePanel("network", trigger),
    bluetooth: (trigger: HTMLButtonElement) => actions.current.togglePanel("bluetooth", trigger),
    teams: (trigger: HTMLButtonElement) => actions.current.togglePanel("teams", trigger),
    github: (trigger: HTMLButtonElement, pointer?: boolean) => actions.current.togglePanel("github", trigger, pointer),
    toggleOverview: (trigger: HTMLButtonElement) => actions.current.toggleOverview(trigger),
    switchTo: (name: string) => actions.current.switchTo(name),
    stopAwake: () => actions.current.stopAwake(),
  }), []);
}

function Bar() {
  const [state, setState] = useState<BarState | null>(null);
  const [parked, setParked] = useState(false);
  const [failed, setFailed] = useState<{ message: string; workspace: string | null; bench: number | null } | null>(null);
  const [keyboard, setKeyboard] = useState(false);
  const passing = useRef(false);
  const gaveBack = useRef(false);
  const bar = useRef<HTMLElement>(null);
  const [focusLayout, setFocusLayout] = useState(false);
  const [panelTrigger, setPanelTrigger] = useState<HTMLButtonElement | null>(null);
  const panel = state?.panel;
  const active = presetValues(state?.display.preset);
  const currentName = state?.workspaces.rows.find((row) => row.showing && row.displayId === state.display.id)?.name ?? null;
  const runningBench = state?.bench && !isTerminal(state.bench) ? state.bench.id : null;
  if (failed && (failed.workspace !== currentName || failed.bench !== runningBench)) setFailed(null);
  const failure = failed?.message ?? null;
  const capsuleMotion = Boolean(state);
  const paired = state?.display.layout === "notch-tab" || state?.display.moreBars
    || (state?.platform === "macos" && state.display.notchHeight > 0 && ["bottom", "rail-left", "rail-right"].includes(state.display.layout));
  const panelSession = panel?.session ?? null;
  const [pointerSession, setPointerSession] = useState<number | null | undefined | "reported">(undefined);
  const hovering = pointerSession === "reported" || pointerSession === panelSession;
  const pointed = useRef<Element[]>([]);
  const pointerIs = useRef<[number, number] | null>(null);
  const systemReports = useRef(false);
  const [wheelClicks, setWheelClicks] = useState(false);
  const point = (target: EventTarget | null) => { pointed.current = markPointed(pointed.current, bar.current, target); };
  const changingPanel = useRef(false);
  const pointAgain = () => {
    if (pointerIs.current) point(document.elementFromPoint?.(...pointerIs.current) ?? null);
  };
  const pointAgainRef = useRef(pointAgain);
  const leaveForHoverRef = useRef(() => {});
  const pointerAtRef = useRef<(x: number, y: number) => void>(() => {});
  const cancelHoverRef = useRef(() => {});
  const focusRef = useRef<(target: EventTarget | null, entering: boolean) => void>(() => {});
  const openPanel = useRef(panel);
  const openedByHover = useRef(false);
  const hoverId = useRef<BarPanelId | null>(null);
  const [peekId, setPeekId] = useState<BarPanelId | null>(null);
  const [peekPanel, setPeekPanel] = useState(panel);
  if (peekPanel !== panel) {
    setPeekPanel(panel);
    if (peekId && panel?.id !== peekId) setPeekId(null);
  }
  const peek = peekId !== null && panel?.id === peekId;
  const markHover = (value: boolean, id: BarPanelId | null = null) => {
    openedByHover.current = value;
    hoverId.current = value ? id : null;
    setPeekId(value ? id : null);
  };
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
    gaveBack.current = false;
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
    markHover(true, id);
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
    markHover(false);
    changePanel(closeFromBar);
  };
  const leaveForHover = () => {
    if (openedByHover.current && openPanel.current) scheduleHover("close", HOVER_CLOSE_MS, closeOnLeave);
    else cancelHover();
  };
  const hoverMoved = ({ target, clientX, clientY }: { target: EventTarget | null; clientX: number; clientY: number }) => {
    if (keyboard) return;
    if (target instanceof Element && target.closest(".bar-panel, .halo-shape")) {
      cancelHover();
      return;
    }
    const reading = hoverPanel(target, clientX, clientY);
    const open = openPanel.current;
    if (!reading) {
      leaveForHover();
      return;
    }
    if (open?.id === reading.id) cancelHover();
    else if (!open || openedByHover.current) {
      scheduleHover(`open:${reading.id}`, open ? HOVER_SWITCH_MS : HOVER_OPEN_MS, () => openOnHover(reading.id, reading.trigger));
    }
  };
  useLayoutEffect(() => {
    openPanel.current = panel;
    leaveForHoverRef.current = () => {
      setPointerSession(undefined);
      pointerIs.current = null;
      point(null);
      leaveForHover();
    };
    pointerAtRef.current = (x, y) => {
      systemReports.current = true;
      pointerIs.current = [x, y];
      setPointerSession("reported");
      const target = document.elementFromPoint(x, y);
      point(target);
      hoverMoved({ target, clientX: x, clientY: y });
    };
    cancelHoverRef.current = cancelHover;
    focusRef.current = (target, entering) => {
      const reading = hoverPanel(target);
      if (reading?.id !== "github") return;
      if (!entering) {
        if (openedByHover.current) leaveForHover();
        else cancelHover();
      } else if (!openPanel.current || openedByHover.current) {
        scheduleHover("open:github", HOVER_OPEN_MS, () => openOnHover("github", reading.trigger));
      }
    };
  });
  const pointerMovedRef = useRef<(event: React.PointerEvent) => void>(() => {});
  const pointerLeftRef = useRef<() => void>(() => {});
  const openBenchDetailsRef = useRef<() => void>(() => {});
  const onKeyDownRef = useRef<(event: globalThis.KeyboardEvent) => void>(() => {});
  const closePanelRef = useRef<() => void>(() => {});
  const pointerMoved = useCallback((event: React.PointerEvent) => pointerMovedRef.current(event), []);
  const pointerLeft = useCallback(() => pointerLeftRef.current(), []);
  const openBenchDetails = useCallback(() => openBenchDetailsRef.current(), []);
  const run = (action: Promise<unknown>) => {
    setFailed(null);
    void action.catch((error: unknown) => setFailed({ message: String(error), workspace: currentName, bench: runningBench }));
  };
  const changePanel = (action: () => Promise<unknown>) => {
    if (changingPanel.current) return;
    changingPanel.current = true;
    run(action().finally(() => { changingPanel.current = false; }));
  };
  const closeFromBar = () => {
    const island = islandOf(bar.current);
    if (island) return island.close().then((closed) => closed ? barPanelClose() : undefined);
    const shrinking = capsuleMotion ? closeIntoCapsule(bar.current, active.speed) : null;
    return shrinking ? shrinking.then(barPanelClose) : barPanelClose();
  };
  const closePanel = () => changePanel(closeFromBar);
  const closePanelToTrigger = () => {
    const trigger = panelTrigger;
    const close = () => closeFromBar().then(() => {
      if (trigger?.isConnected && !gaveBack.current) trigger.focus({ preventScroll: true });
    });
    if (opening.current) run(opening.current.opened.then(close));
    else changePanel(close);
  };
  const togglePanel = (id: BarPanelId, trigger: HTMLButtonElement, pointer = false) => {
    // The GitHub panel follows the pointer: a click shows it as hovering
    // would, without taking focus, and it closes once the pointer leaves.
    if (pointer && id === "github" && !(panel?.id === id && !openedByHover.current)) {
      if (opening.current?.hover && opening.current.id === id) return;
      cancelHover();
      openOnHover(id, trigger);
      return;
    }
    cancelHover();
    if (opening.current?.hover && opening.current.id === id) {
      markHover(false);
      run(opening.current.opened.then(barPanelPin));
      return;
    }
    if (panel?.id === id && openedByHover.current) {
      markHover(false);
      run(barPanelPin());
      return;
    }
    markHover(false);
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
    await (islandOf(bar.current) ? closeFromBar() : barPanelClose());
    await barSwitchWorkspace(name);
  });

  // A finished Bench's problem comes first while its card shows.
  const stops = (includeWidgets: boolean) => Array.from(bar.current?.querySelectorAll<HTMLButtonElement>(
    includeWidgets ? FOCUS_STOPS : "nav .bar-slot, .bench-details",
  ) ?? []).filter((button) => !button.closest("[inert]"))
    .sort((a, b) => Number(b.matches(".bench-details")) - Number(a.matches(".bench-details")));
  const leave = () => {
    setKeyboard(false);
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    if (!passing.current) void barRelease().catch(() => {});
  };
  const switchPanel = (step: 1 | -1) => {
    const triggers = Array.from(bar.current?.querySelectorAll<HTMLButtonElement>("button[data-panel-trigger]") ?? [])
      .filter((button) => !button.closest("[inert]") && hoverPanel(button));
    const current = panel && bar.current ? panelTriggerFor(bar.current, panel.id) : null;
    const at = triggers.findIndex((button) => button === current);
    if (at < 0 || triggers.length < 2) return;
    const next = triggers[(at + step + triggers.length) % triggers.length];
    const reading = hoverPanel(next);
    if (!reading) return;
    next.focus({ preventScroll: true });
    togglePanel(reading.id, next);
  };
  const onKeyDown = (event: globalThis.KeyboardEvent) => {
    if (!keyboard && !panel && !opening.current) return;
    if (event.key === "Escape") {
      event.preventDefault();
      if (panel || opening.current) closePanelToTrigger();
      else leave();
      return;
    }
    const active = document.activeElement;
    if (panel) {
      const island = islandOf(bar.current);
      const side = bar.current?.dataset.side ?? "top";
      const across = side === "top" || side === "bottom";
      const [back, forward] = across ? ["ArrowLeft", "ArrowRight"] : ["ArrowUp", "ArrowDown"];
      const inward = { top: "ArrowDown", bottom: "ArrowUp", left: "ArrowRight", right: "ArrowLeft" }[side];
      if ((event.key === back || event.key === forward) && arrowsFree(active)) {
        event.preventDefault();
        switchPanel(event.key === forward ? 1 : -1);
      } else if (island && event.key === inward && active?.matches("[data-panel-trigger]")) {
        const details = bar.current?.querySelector<HTMLElement>(".bar-panel[data-panel]");
        const entry = details?.querySelector<HTMLElement>("input[type=range]")
          ?? details?.querySelector<HTMLElement>(".bar-panel-title[tabindex]")
          ?? details?.querySelector<HTMLElement>("button, [tabindex='0']");
        if (entry) {
          event.preventDefault();
          entry.focus({ preventScroll: true });
        }
      }
      return;
    }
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

  useLayoutEffect(() => {
    onKeyDownRef.current = onKeyDown;
    closePanelRef.current = closePanel;
    pointerMovedRef.current = (event) => {
      if (systemReports.current) {
        pointAgain();
        return;
      }
      if (!hovering) setPointerSession(panelSession);
      pointerIs.current = [event.clientX, event.clientY];
      point(event.target);
      if (!event.buttons && event.pointerType !== "touch") hoverMoved(event);
    };
    pointerLeftRef.current = () => {
      if (systemReports.current) return;
      setPointerSession(undefined);
      pointerIs.current = null;
      point(null);
      leaveForHover();
    };
  });

  useEffect(() => {
    const listener = (event: globalThis.KeyboardEvent) => onKeyDownRef.current(event);
    document.addEventListener("keydown", listener);
    return () => document.removeEventListener("keydown", listener);
  }, []);

  useEffect(() => {
    const press = () => cancelHoverRef.current();
    document.addEventListener("pointerdown", press);
    return () => document.removeEventListener("pointerdown", press);
  }, []);

  const hasPanel = Boolean(panel);
  useEffect(() => {
    if (!hasPanel) return;
    const onPointerDown = (event: PointerEvent) => {
      if (event.target instanceof Element && !event.target.closest(".bar-panel, .halo-shape, [data-panel-trigger], .bar-device-cup")) {
        closePanelRef.current();
      }
    };
    document.addEventListener("pointerdown", onPointerDown);
    return () => document.removeEventListener("pointerdown", onPointerDown);
  }, [hasPanel]);

  useEffect(() => {
    if (!panel || panel.id !== hoverId.current) {
      openedByHover.current = false;
      hoverId.current = null;
    }
  }, [panel]);

  useEffect(() => {
    const root = bar.current;
    if (!keyboard || !root) return;
    const entered = (event: FocusEvent) => focusRef.current(event.target, true);
    const left = (event: FocusEvent) => focusRef.current(event.target, false);
    root.addEventListener("focusin", entered);
    root.addEventListener("focusout", left);
    return () => {
      root.removeEventListener("focusin", entered);
      root.removeEventListener("focusout", left);
    };
  }, [keyboard]);

  useEffect(() => {
    const left = getCurrentWindow().listen(BAR_POINTER_LEFT_EVENT, () => leaveForHoverRef.current());
    const at = getCurrentWindow().listen<[number, number]>(BAR_POINTER_EVENT, ({ payload: [x, y] }) => pointerAtRef.current(x, y));
    const wheel = getCurrentWindow().listen<boolean>(BAR_WHEEL_EVENT, ({ payload }) => setWheelClicks(payload));
    return () => {
      cancelHoverRef.current();
      void left.then((unlisten) => unlisten()).catch(() => {});
      void at.then((unlisten) => unlisten()).catch(() => {});
      void wheel.then((unlisten) => unlisten()).catch(() => {});
    };
  }, []);

  useLayoutEffect(() => { pointAgainRef.current(); }, [state]);

  useEffect(() => {
    const scrolled = () => pointAgainRef.current();
    document.addEventListener("scroll", scrolled, { capture: true, passive: true });
    return () => document.removeEventListener("scroll", scrolled, { capture: true });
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
        setState((current) => advanced(current, snapshot));
      }
    };
    const subscription = getCurrentWindow().listen<BarState>(BAR_STATE_EVENT, ({ payload }) => update(payload));
    const focus = getCurrentWindow().listen<BarFocusStart | null>(BAR_FOCUS_EVENT, ({ payload }) => {
      if (disposed) return;
      passing.current = false;
      gaveBack.current = false;
      setKeyboard(true);
      if (payload === "layout") {
        const trigger = bar.current?.querySelector<HTMLButtonElement>(`.bar-workspace[aria-current]:not(.${LEAVING})`);
        if (!trigger) return leave();
        if (openPanel.current?.id !== "overview") trigger.click();
        setFocusLayout(true);
        bar.current?.querySelector<HTMLButtonElement>(".bar-overview-layout-options [aria-pressed='true']")?.focus();
        return;
      }
      if (payload && payload !== "first" && payload !== "last") {
        const trigger = bar.current && panelTriggerFor(bar.current, payload);
        if (!trigger) return leave();
        trigger.focus({ preventScroll: true });
        trigger.click();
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
      gaveBack.current = true;
      setKeyboard(false);
      if (document.activeElement instanceof HTMLElement && document.activeElement.matches(".bar-slot, .bench-details")) {
        document.activeElement.blur();
      }
    });
    const parking = getCurrentWindow().listen(BAR_PARKED_EVENT, () => { if (!disposed) setParked(true); });
    void Promise.all([subscription, parking]).then(() => disposed ? undefined : barState().then(update)).catch(() => {});
    return () => {
      disposed = true;
      void subscription.then((unlisten) => unlisten()).catch(() => {});
      void focus.then((unlisten) => unlisten()).catch(() => {});
      void resigned.then((unlisten) => unlisten()).catch(() => {});
      void parking.then((unlisten) => unlisten()).catch(() => {});
    };
  }, []);

  const iconOwedAt = !parked && state?.frontApp && state.frontApp.icon === undefined ? state.revision : null;
  useEffect(() => {
    if (iconOwedAt === null) return;
    let disposed = false;
    void barState().then((snapshot) => {
      if (!disposed) setState((current) => current && advanced(current, snapshot));
    }).catch(() => {});
    return () => { disposed = true; };
  }, [iconOwedAt]);

  useGlass(bar, active.theme, active.sleeve, state && !parked ? `${state.display.layout}:${state.display.id}` : null, state?.display.preset?.skin,
    (state?.platform ?? "macos") === "macos");
  useWorkspaceSwitch(bar, currentName, {
    enabled: capsuleMotion, speed: active.speed, sweep: active.sweep, rim: themeOf(state?.display.preset?.skin)?.turnsRim,
  });
  const partsShape = state && !parked ? partsKey(state.display.shape) : null;
  useDrawnParts(bar, partsShape && failure ? `${partsShape}:failed` : partsShape);
  useNativeTooltips(bar, state?.platform === "macos" && !parked);

  const [isTabWindow] = useState(() => getCurrentWindow().label.endsWith("-tab"));
  const activeState = state && !parked ? state : null;
  const activeRail = activeState?.display.layout === "rail-left" || activeState?.display.layout === "rail-right";
  const benchNotch = useBenchNotch(
    activeState ? (activeState.bench ?? null) : undefined,
    Boolean(activeState) && !activeRail,
    Boolean(panel),
    state?.display.preset?.skin,
  );
  const layoutNotice = useLayoutNotice({
    root: bar,
    ready: Boolean(activeState) && !activeRail,
    benchShown: Boolean(benchNotch.shown ?? benchNotch.caught),
    panelOpen: Boolean(panel),
    speed: active.speed,
  });
  useLayoutEffect(() => {
    openBenchDetailsRef.current = () => {
      const profileId = benchNotch.shown?.profileId;
      benchNotch.closeNow();
      run(barOpenBenches(profileId));
    };
  });
  const activeWidgetsSetting = activeState?.display.widgets;
  const activeWidgets = useMemo(() => {
    if (!activeWidgetsSetting) return [];
    const groups = widgetGroups(activeWidgetsSetting);
    return [...groups.left, ...groups.centre, ...groups.right];
  }, [activeWidgetsSetting]);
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

  const needsNetwork = Boolean(activeState && !activeNotchTab && activeWidgets.includes("network"));
  const needsBluetooth = Boolean(activeState && !activeNotchTab && activeWidgets.includes("bluetooth"));
  const needsTeams = Boolean(activeState && !activeNotchTab && activeWidgets.includes("teams"));
  const needsGithub = Boolean(activeState && !activeNotchTab && activeWidgets.includes("github"));

  const detail = activeState && panel && (panel.id !== "overview" || activeState.workspaces.managing) && (
    <Suspense fallback={null}>
      <PanelHost
        key={panel.session}
        panel={panel}
        displayId={activeState.display.id}
        platform={activeState.platform ?? "macos"}
        layout={activeState.display.layout}
        trigger={panelTrigger}
        onSwitch={switchFromOverview}
        onLayout={(name, layout) => run(barSetWorkspaceLayout(name, layout))}
        focusLayout={focusLayout}
        theme={themeOf(activeState.display.preset?.skin)?.id ?? null}
        island={growsIsland(activeState.display)}
        peek={peek}
      />
    </Suspense>
  );

  return (
    <DrawnFace value={activeState && (
      <SteadyBarFace state={activeState} actions={steady} barRef={bar} failure={failure}
        bench={benchNotch} onOpenBenchDetails={openBenchDetails} notice={layoutNotice} detail={detail}
        keyboard={keyboard} hovering={hovering} wheelClicks={wheelClicks} onPointerMove={pointerMoved} onPointerLeave={pointerLeft} />
    )}>
      <BarReadings platform={state?.platform ?? "macos"} device={needsDevice} system={needsSystem} ai={needsAi} network={needsNetwork}
        bluetooth={needsBluetooth} teams={needsTeams} github={needsGithub} />
    </DrawnFace>
  );
}
