import { useCallback, useEffect, useRef, useState, type FocusEvent, type RefObject } from "react";
import { reducedMotion } from "../../app/motion";
import { barBenchExpand, barPointerPosition, type BenchProgress } from "../api";
import {
  dwellMs,
  FAST_FLASH_MS,
  FAST_RUN_MS,
  foldOutMs,
  HOVER_LEAVE_CLOSE_MS,
  isFastCleanRun,
  isTerminal,
} from "./benchProgress";

export interface BenchNotchState {
  shown: BenchProgress | null;
  open: boolean;
  fastFlash: number;
  nodeRef: RefObject<HTMLDivElement | null>;
  onPointerEnter: () => void;
  onPointerLeave: () => void;
  onFocus: () => void;
  onBlur: (event: FocusEvent<HTMLElement>) => void;
  closeNow: () => void;
}

type ClosePhase = { id: number; status: "folding" | "closed" } | null;

export function useBenchNotch(
  bench: BenchProgress | null | undefined,
  enabled: boolean,
  panelOpen: boolean,
  motionSpeed = 1.5,
): BenchNotchState {
  const [initialStaleId, setInitialStaleId] = useState<number | null | undefined>(() =>
    bench === undefined ? undefined : bench && isTerminal(bench) ? bench.id : null,
  );
  const [expandedId, setExpandedId] = useState<number | null>(() =>
    bench && !isTerminal(bench) && bench.durationMs >= FAST_RUN_MS ? bench.id : null,
  );
  const [phase, setPhase] = useState<ClosePhase>(null);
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
  const fast = Boolean(bench) && enabled && !panelOpen && !stale && isFastCleanRun(bench!, wasExpanded);
  const closed = Boolean(bench) && phase?.id === bench?.id && phase?.status === "closed";
  const folding = Boolean(bench) && phase?.id === bench?.id && phase?.status === "folding";
  const active = Boolean(bench) && enabled && !panelOpen && !stale && !waitingForThreshold && !fast && !closed;
  const shown = active ? bench ?? null : null;
  const open = active && !folding;
  const fastFlash = fast && !reducedMotion() && bench && flashDoneId !== bench.id ? bench.id : 0;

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
    if (reducedMotion()) {
      setPhase({ id, status: "closed" });
      return;
    }
    setPhase({ id, status: "folding" });
    foldTimer.current = window.setTimeout(() => {
      foldTimer.current = null;
      setPhase({ id, status: "closed" });
    }, foldOutMs(motionSpeed));
  }, [motionSpeed]);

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

  useEffect(() => {
    clearTimer(delayTimer);
    if (!enabled || panelOpen || !bench || isTerminal(bench) || expandedId === bench.id) return;
    const id = bench.id;
    const remaining = Math.max(0, FAST_RUN_MS - bench.durationMs);
    delayTimer.current = window.setTimeout(() => {
      delayTimer.current = null;
      setExpandedId(id);
    }, remaining);
    return () => clearTimer(delayTimer);
  }, [bench, enabled, panelOpen, expandedId]);

  useEffect(() => {
    if (!active) {
      hovering.current = false;
      focused.current = false;
    }
  }, [active]);

  useEffect(() => {
    if (nativeExpanded.current === active) return;
    nativeExpanded.current = active;
    void barBenchExpand(active).catch(() => {});
  }, [active]);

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

  return {
    shown,
    open,
    fastFlash,
    nodeRef,
    onPointerEnter,
    onPointerLeave,
    onFocus,
    onBlur,
    closeNow,
  };
}
