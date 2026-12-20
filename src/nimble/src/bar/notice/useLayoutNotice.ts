import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState, type RefObject } from "react";
import { reducedMotion } from "../../app/motion";
import { BAR_LAYOUT_EVENT, barNoticeExpand, barNoticePlace, type LayoutNotice } from "../api";
import { noticeTiming } from "./layoutNotice";

export interface LayoutNoticeState {
  shown: LayoutNotice | null;
  open: boolean;
}

const HIDDEN: LayoutNoticeState = { shown: null, open: false };

export function useLayoutNotice({ root, ready, benchShown, panelOpen, speed }: {
  root: RefObject<HTMLElement | null>;
  ready: boolean;
  benchShown: boolean;
  panelOpen: boolean;
  speed: number;
}): LayoutNoticeState {
  const [notice, setNotice] = useState<LayoutNoticeState>(HIDDEN);
  const [waiting, setWaiting] = useState<LayoutNotice | null>(null);
  const skips = useRef({ ready, benchShown });
  useEffect(() => { skips.current = { ready, benchShown }; });

  const blocked = !ready || benchShown;
  if (blocked && (notice.shown || waiting)) {
    setNotice(HIDDEN);
    setWaiting(null);
  } else if (panelOpen && notice.shown) {
    setNotice(HIDDEN);
  } else if (!panelOpen && waiting) {
    setNotice({ shown: waiting, open: true });
    setWaiting(null);
  }

  useEffect(() => {
    const changes = getCurrentWindow().listen<LayoutNotice>(BAR_LAYOUT_EVENT, ({ payload }) => {
      if (!skips.current.ready || skips.current.benchShown) return;
      setWaiting((before) => {
        if (payload.step) return payload.style === "all" ? { ...payload, style: "drop" } : payload;
        if (payload.sent) return payload;
        const previous = (before?.sent ? undefined : before?.previous) ?? payload.previous;
        return previous === payload.layout ? null : { ...payload, previous };
      });
    });
    return () => { void changes.then((stop) => stop()).catch(() => {}); };
  }, []);

  const { shown, open } = notice;
  useEffect(() => {
    if (!shown) return;
    const still = reducedMotion();
    const timing = noticeTiming(speed);
    const timer = open
      ? window.setTimeout(() => setNotice({ shown, open: false }), (still ? 0 : timing.open) + shown.stayMs)
      : window.setTimeout(() => setNotice(HIDDEN), still ? 0 : timing.close);
    return () => window.clearTimeout(timer);
  }, [shown, open, speed]);

  const expanded = shown !== null;
  useEffect(() => {
    if (!expanded) return;
    void barNoticeExpand(true).catch(() => {});
    return () => { void barNoticeExpand(false).catch(() => {}); };
  }, [expanded]);

  useEffect(() => {
    if (!shown) return;
    const place = () => {
      const skin = root.current?.querySelector(".bar-notice-skin");
      if (!skin) return;
      const { left, top, right, bottom } = skin.getBoundingClientRect();
      void barNoticePlace([left, top, right, bottom]).catch(() => {});
    };
    place();
    window.addEventListener("resize", place);
    return () => window.removeEventListener("resize", place);
  }, [root, shown]);

  return notice;
}
