import { listen } from "@tauri-apps/api/event";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { runtime } from "../runtime/api";
import type { Platform } from "../runtime/types";
import { HIGHLIGHT_STATE_EVENT, highlight } from "./api";
import { framedRect, markClassName, markColor, markOffset, normalise, radius, type HighlightSettings, type HighlightState } from "./highlight";
import "./focus.css";

function ownLabel(): string | null {
  return new URLSearchParams(window.location.search).get("label");
}

function sameRawSettings(a: HighlightSettings | null, b: HighlightSettings): boolean {
  return !!a
    && a.enabled === b.enabled
    && a.mark === b.mark
    && a.color === b.color
    && a.blend === b.blend
    && a.width === b.width
    && a.opacity === b.opacity
    && a.roundness === b.roundness
    && a.placement === b.placement
    && a.motion === b.motion
    && a.signals === b.signals;
}

function showsMark(state: HighlightState | null): boolean {
  if (!state || !state.visible || !state.settings.enabled) return false;
  if (state.fill != null) return true;
  return state.mark !== false && state.rect !== null;
}

function applyMark(element: HTMLDivElement, state: HighlightState, platform: string, visualChanged: boolean) {
  const { settings } = state;
  const out = markOffset(settings);
  const style = element.style;
  if (state.fill != null) {
    const edge = `${state.fill - out}px`;
    style.left = edge;
    style.top = edge;
    style.right = edge;
    style.bottom = edge;
    style.width = "";
    style.height = "";
  } else if (state.rect) {
    const frame = framedRect(state.rect, out, { width: window.innerWidth, height: window.innerHeight });
    style.left = `${frame.x}px`;
    style.top = `${frame.y}px`;
    style.width = `${frame.width}px`;
    style.height = `${frame.height}px`;
    style.right = "";
    style.bottom = "";
  }
  if (visualChanged) {
    const solid = state.fill != null ? false : state.solid;
    const moving = state.fill != null ? true : !!state.moving;
    const nextClass = markClassName(settings, state.signal, solid, moving);
    if (element.className !== nextClass) element.className = nextClass;
    style.setProperty("--hl-color", markColor(settings, state.deskColor, state.signal));
    style.setProperty("--hl-w", `${settings.width}px`);
    style.setProperty("--hl-r", `${radius(settings, platform) + out}px`);
    style.setProperty("--hl-o", String(solid ? 1 : settings.opacity / 100));
    style.setProperty("--hl-blend", String(solid ? 0 : settings.blend / 100));
  }
}

export default function HighlightWindow() {
  const platformRef = useRef<Platform>("macos");
  const stateRef = useRef<HighlightState | null>(null);
  const lastSettingsRef = useRef<HighlightSettings | null>(null);
  const markRef = useRef<HTMLDivElement>(null);
  const [showMark, setShowMark] = useState(false);

  useEffect(() => {
    document.documentElement.classList.add("highlight-window");
    return () => document.documentElement.classList.remove("highlight-window");
  }, []);

  useLayoutEffect(() => {
    const current = stateRef.current;
    if (current && showMark && markRef.current) {
      applyMark(markRef.current, current, platformRef.current, true);
    }
  }, [showMark]);

  useEffect(() => {
    runtime({ kind: "platform" })
      .then((next) => {
        platformRef.current = next;
        const current = stateRef.current;
        if (current && markRef.current) applyMark(markRef.current, current, next, true);
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    let live = false;
    const receive = (payload: HighlightState) => {
      const prev = stateRef.current;
      const settingsChanged = !sameRawSettings(lastSettingsRef.current, payload.settings);
      const settings = settingsChanged ? normalise(payload.settings) : lastSettingsRef.current!;
      lastSettingsRef.current = settings;
      const next: HighlightState = settings === payload.settings ? payload : { ...payload, settings };
      stateRef.current = next;
      const nextShow = showsMark(next);
      const prevShow = showsMark(prev);
      const visualChanged = !prev
        || settingsChanged
        || prev.deskColor !== next.deskColor
        || prev.signal !== next.signal
        || prev.solid !== next.solid
        || prev.moving !== next.moving
        || prev.fill !== next.fill;
      if (nextShow !== prevShow) {
        setShowMark(nextShow);
        return;
      }
      if (nextShow && markRef.current) {
        applyMark(markRef.current, next, platformRef.current, visualChanged);
      }
    };
    highlight({ kind: "state" })
      .then((loaded) => {
        if (!live) receive(loaded);
      })
      .catch(() => {});
    const label = ownLabel();
    const stop = listen<HighlightState>(HIGHLIGHT_STATE_EVENT, (event) => {
      if (label && event.payload.label && event.payload.label !== label) return;
      live = true;
      receive(event.payload);
    });
    return () => {
      void stop.then((unlisten) => unlisten()).catch(() => {});
    };
  }, []);

  return (
    <div className="hl-surface">
      {showMark && <div ref={markRef} className="hl-mark" data-testid="highlight-mark" aria-hidden="true" />}
    </div>
  );
}
