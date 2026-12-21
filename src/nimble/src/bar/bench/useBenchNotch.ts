import { useCallback, useEffect, useMemo, useRef, useState, type FocusEvent, type RefObject } from "react";
import { reducedMotion } from "../../app/motion";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { BAR_BENCH_CAUGHT_EVENT, barBenchExpand, barPointerPosition, type BenchProgress, type CaughtBench } from "../api";
import {
  dwellMs,
  FAST_FLASH_MS,
  FAST_RUN_MS,
  foldOutMs,
  HOVER_LEAVE_CLOSE_MS,
  isFastCleanRun,
  isTerminal,
  TAB_LEAVES_MS,
} from "./benchProgress";

export interface BenchNotchState {
  shown: BenchProgress | null;
  open: boolean;
  /** The Bench whose tab hangs under the notch, from its key press until its card has unfolded. */
  caught: CaughtTab | null;
  fastFlash: number;
  nodeRef: RefObject<HTMLDivElement | null>;
  onPointerEnter: () => void;
  onPointerLeave: () => void;
  onFocus: () => void;
  onBlur: (event: FocusEvent<HTMLElement>) => void;
  closeNow: () => void;
}

export interface CaughtTab {
  bench: Pick<BenchProgress, "profileId" | "color" | "glyph">;
  /** The same for a press and the run it started, so the tab goes on without a break. */
  key: string;
  /** How long ago the key was pressed when the bar heard of it. */
  since: number;
}

interface Press {
  bench: CaughtBench;
  token: number;
  since: number;
  opensAt: number;
  /** The run the bar already had. */
  before: number | undefined;
  /** The run this press started. */
  run?: number;
}

/** A run that has not begun by now will not, or brings its own tab. */
const PRESS_LIMIT_MS = 3000;

/** Follows the Bench keys the Leader menu reports, each from the moment it is pressed. */
function usePress(bench: BenchProgress | null | undefined): Press | null {
  const [press, setPress] = useState<Press | null>(null);
  const latest = useRef(bench);
  useEffect(() => { latest.current = bench; }, [bench]);

  useEffect(() => {
    let token = 0;
    const heard = getCurrentWindow().listen<CaughtBench | null>(BAR_BENCH_CAUGHT_EVENT, ({ payload }) => {
      if (!payload) {
        setPress((current) => current?.run === undefined ? null : current);
        return;
      }
      const since = Math.min(FAST_RUN_MS, Math.max(0, Date.now() - payload.at));
      token += 1;
      setPress({ bench: payload, token, since, opensAt: performance.now() + FAST_RUN_MS - since, before: latest.current?.id });
    });
    return () => void heard.then((unlisten) => unlisten()).catch(() => {});
  }, []);

  const waiting = press?.run === undefined ? press?.token : undefined;
  useEffect(() => {
    if (waiting === undefined) return;
    const timer = window.setTimeout(() => setPress((current) => current?.token === waiting && current.run === undefined ? null : current), PRESS_LIMIT_MS);
    return () => window.clearTimeout(timer);
  }, [waiting]);

  if (press && press.run === undefined && bench && bench.id !== press.before && bench.profileId === press.bench.profileId) {
    const started = { ...press, run: bench.id };
    setPress(started);
    return started;
  }
  return press;
}

type ClosePhase = { id: number; status: "folding" | "closed" } | null;

export function useBenchNotch(
  bench: BenchProgress | null | undefined,
  enabled: boolean,
  panelOpen: boolean,
  skin = "monolith",
): BenchNotchState {
  const press = usePress(bench);
  const pressed = press?.run === undefined ? press : null;
  const mine = press !== null && press.run !== undefined && press.run === bench?.id ? press : null;
  const [initialStaleId, setInitialStaleId] = useState<number | null | undefined>(() =>
    bench === undefined ? undefined : bench && isTerminal(bench) ? bench.id : null,
  );
  const [expandedId, setExpandedId] = useState<number | null>(() =>
    bench && !isTerminal(bench) && bench.durationMs >= FAST_RUN_MS ? bench.id : null,
  );
  const [phase, setPhase] = useState<ClosePhase>(null);
  const [tabGoneId, setTabGoneId] = useState<number | null>(null);
  const [flashDoneId, setFlashDoneId] = useState<number | null>(null);

  if (bench !== undefined && initialStaleId === undefined) {
    setInitialStaleId(bench && isTerminal(bench) ? bench.id : null);
  }
  if (
    bench
    && !isTerminal(bench)
    && bench.durationMs >= FAST_RUN_MS
    && expandedId !== bench.id
  ) {
    setExpandedId(bench.id);
    if (phase?.id === bench.id) setPhase(null);
  }

  // A press takes the last run's place, and that run does not come back.
  if (pressed && bench && isTerminal(bench) && bench.id === pressed.before) {
    if (phase?.id !== bench.id || phase.status !== "closed") setPhase({ id: bench.id, status: "closed" });
    if (flashDoneId !== bench.id) setFlashDoneId(bench.id);
  }

  const nodeRef = useRef<HTMLDivElement | null>(null);
  const nativeExpanded = useRef(false);
  const hovering = useRef(false);
  const focused = useRef(false);
  const dwellWaiting = useRef(false);
  const delayTimer = useRef<number | null>(null);
  const dwellTimer = useRef<number | null>(null);
  const foldTimer = useRef<number | null>(null);
  const flashTimer = useRef<number | null>(null);

  const clearTimer = (ref: { current: number | null }) => {
    if (ref.current !== null) {
      window.clearTimeout(ref.current);
      ref.current = null;
    }
  };

  const stale = Boolean(bench) && bench?.id === initialStaleId && expandedId !== bench?.id;
  const wasExpanded = Boolean(bench) && expandedId === bench?.id;
  const waitingForThreshold = Boolean(bench) && !isTerminal(bench!) && !wasExpanded;
  const fast = Boolean(bench) && !pressed && enabled && !panelOpen && !stale && isFastCleanRun(bench!, wasExpanded);
  const closed = Boolean(bench) && phase?.id === bench?.id && phase?.status === "closed";
  const folding = Boolean(bench) && phase?.id === bench?.id && phase?.status === "folding";
  const active = Boolean(bench) && !pressed && enabled && !panelOpen && !stale && !waitingForThreshold && !fast && !closed;
  const shown = active ? bench ?? null : null;
  const open = active && !folding;
  const catching = Boolean(bench) && !pressed && enabled && !panelOpen && !stale && (waitingForThreshold || (open && tabGoneId !== bench?.id));
  const catchingPress = pressed !== null && enabled && !panelOpen;
  const caught = useMemo<CaughtTab | null>(() => catchingPress && pressed ? { bench: pressed.bench, key: `press-${pressed.token}`, since: pressed.since }
    : catching && bench ? { bench, key: mine ? `press-${mine.token}` : `run-${bench.id}`, since: mine?.since ?? 0 }
    : null, [catchingPress, pressed, catching, bench, mine]);
  const fastFlash = fast && bench && flashDoneId !== bench.id ? bench.id : 0;

  const isFocused = () => {
    if (!focused.current) return false;
    const node = nodeRef.current;
    if (!node || !node.contains(document.activeElement)) {
      focused.current = false;
      return false;
    }
    return true;
  };

  const isPointerOver = async () => {
    const [x, y] = await barPointerPosition();
    const card = nodeRef.current?.getBoundingClientRect();
    return card !== undefined && x >= card.left && x <= card.right && y >= card.top && y <= card.bottom;
  };

  const beginFold = useCallback((id: number) => {
    dwellWaiting.current = false;
    focused.current = false;
    clearTimer(dwellTimer);
    clearTimer(foldTimer);
    setPhase({ id, status: "folding" });
    foldTimer.current = window.setTimeout(() => {
      foldTimer.current = null;
      setPhase({ id, status: "closed" });
    }, foldOutMs(skin, reducedMotion()));
  }, [skin]);

  const foldAfter = useCallback((id: number, wait: number) => {
    const check = () => {
      dwellTimer.current = null;
      if (isFocused()) return;
      if (!hovering.current) {
        beginFold(id);
        return;
      }
      void isPointerOver().catch(() => false).then((inside) => {
        if (!dwellWaiting.current || dwellTimer.current !== null) return;
        if (inside) dwellTimer.current = window.setTimeout(check, HOVER_LEAVE_CLOSE_MS);
        else beginFold(id);
      });
    };
    dwellTimer.current = window.setTimeout(check, wait);
  }, [beginFold]);

  const opensAt = mine?.opensAt;
  useEffect(() => {
    clearTimer(delayTimer);
    if (!enabled || panelOpen || !bench || isTerminal(bench) || expandedId === bench.id) return;
    const id = bench.id;
    // A pressed key's card opens 300 ms after the press, however late its run began.
    const remaining = Math.max(0, Math.min(FAST_RUN_MS - bench.durationMs, opensAt === undefined ? Infinity : opensAt - performance.now()));
    delayTimer.current = window.setTimeout(() => {
      delayTimer.current = null;
      setExpandedId(id);
    }, remaining);
    return () => clearTimer(delayTimer);
  }, [bench, enabled, panelOpen, expandedId, opensAt]);

  useEffect(() => {
    if (!active) {
      hovering.current = false;
      focused.current = false;
    }
  }, [active]);

  useEffect(() => {
    const needed = active || catching || catchingPress;
    if (nativeExpanded.current === needed) return;
    nativeExpanded.current = needed;
    void barBenchExpand(needed).catch(() => {});
  }, [active, catching, catchingPress]);

  const openId = open ? bench?.id : undefined;
  useEffect(() => {
    if (openId === undefined) return;
    const timer = window.setTimeout(() => setTabGoneId(openId), TAB_LEAVES_MS);
    return () => window.clearTimeout(timer);
  }, [openId]);

  useEffect(() => {
    clearTimer(dwellTimer);
    dwellWaiting.current = false;
    if (!open || !bench || !isTerminal(bench)) return;
    dwellWaiting.current = true;
    foldAfter(bench.id, dwellMs(bench, reducedMotion()));
    return () => {
      dwellWaiting.current = false;
      clearTimer(dwellTimer);
    };
  }, [bench, open, foldAfter]);

  useEffect(() => {
    clearTimer(flashTimer);
    if (!fastFlash || !bench) return;
    const id = bench.id;
    flashTimer.current = window.setTimeout(() => {
      flashTimer.current = null;
      setFlashDoneId(id);
    }, FAST_FLASH_MS);
    return () => clearTimer(flashTimer);
  }, [fastFlash, bench]);

  useEffect(() => () => {
    clearTimer(delayTimer);
    clearTimer(dwellTimer);
    clearTimer(foldTimer);
    clearTimer(flashTimer);
    if (nativeExpanded.current) {
      nativeExpanded.current = false;
      void barBenchExpand(false).catch(() => {});
    }
  }, []);

  const scheduleResume = useCallback(() => {
    if (!hovering.current && !isFocused() && dwellWaiting.current && dwellTimer.current === null && bench) {
      foldAfter(bench.id, HOVER_LEAVE_CLOSE_MS);
    }
  }, [bench, foldAfter]);

  const onPointerEnter = useCallback(() => {
    hovering.current = true;
  }, []);

  const onPointerLeave = useCallback(() => {
    hovering.current = false;
    scheduleResume();
  }, [scheduleResume]);

  const onFocus = useCallback(() => {
    focused.current = true;
  }, []);

  const onBlur = useCallback((event: FocusEvent<HTMLElement>) => {
    if (!event.currentTarget.contains(event.relatedTarget as Node | null)) {
      focused.current = false;
      scheduleResume();
    }
  }, [scheduleResume]);

  const closeNow = useCallback(() => {
    if (bench) beginFold(bench.id);
  }, [bench, beginFold]);

  return useMemo(() => ({
    shown,
    open,
    caught,
    fastFlash,
    nodeRef,
    onPointerEnter,
    onPointerLeave,
    onFocus,
    onBlur,
    closeNow,
  }), [shown, open, caught, fastFlash, onPointerEnter, onPointerLeave, onFocus, onBlur, closeNow]);
}
