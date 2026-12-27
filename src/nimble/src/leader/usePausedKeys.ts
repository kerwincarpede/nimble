import { useCallback, useEffect, useRef } from "react";
import { readyToRecord } from "../app/keyLayout";
import { liveWorkspaces } from "../live-workspaces/api";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import type { Platform } from "../runtime/types";
import { usePageEvent } from "../runtime/usePageEvent";
import { leader } from "./api";

const RENEW_EVERY = 10_000;

const pause = (paused: boolean) => Promise.allSettled([
  liveWorkspaces({ kind: "recordKeys", recording: paused }),
  leader({ kind: "recordTrigger", enabled: paused }),
]);

export function usePausedKeys(active: boolean, platform: Platform) {
  const queue = useRef<Promise<unknown>>(Promise.resolve());
  const next = useCallback((paused: boolean) => { queue.current = queue.current.then(() => pause(paused)); }, []);
  usePageEvent(CONFIG_CHANGED_EVENT, () => next(true), active);
  useEffect(() => {
    if (!active) return;
    next(true);
    void readyToRecord(platform);
    const timer = window.setInterval(() => next(true), RENEW_EVERY);
    return () => {
      window.clearInterval(timer);
      next(false);
    };
  }, [active, next, platform]);
}
