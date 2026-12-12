import { useLayoutEffect, useRef } from "react";

export const SHIFT_HOLD_MS = 150;

const TYPING = 'input:not([type="checkbox"], [type="radio"], [type="range"]), textarea, select, [contenteditable=""], [contenteditable="true"], .listening';
const ON_TOP = '[role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"]';

function busyAt(target: EventTarget | null): boolean {
  return (target instanceof Element && !!target.closest(TYPING)) || !!document.querySelector(ON_TOP);
}

interface HeldShift {
  ready: boolean;
  companions: readonly string[];
  onHold: () => void;
  onKeep: () => void;
  onRelease: () => void;
}

export function useHeldShift(options: HeldShift) {
  const latest = useRef(options);
  useLayoutEffect(() => {
    latest.current = options;
  });

  useLayoutEffect(() => {
    const held = new Set<string>();
    let pressing = false;
    let timer: number | undefined;
    const cancel = () => window.clearTimeout(timer);
    const release = () => {
      held.clear();
      cancel();
      latest.current.onRelease();
    };
    const keyDown = (event: KeyboardEvent) => {
      if (busyAt(event.target)) return release();
      if (event.key !== "Shift" && !event.code.startsWith("Shift")) {
        if (!event.shiftKey) release();
        else if (!latest.current.companions.includes(event.code)) cancel();
        return;
      }
      if (event.repeat) return;
      if (held.has(event.code)) held.clear();
      held.add(event.code);
      if (held.size > 1 || pressing || !latest.current.ready) return;
      cancel();
      timer = window.setTimeout(() => {
        if (latest.current.ready && !busyAt(document.activeElement)) latest.current.onHold();
      }, SHIFT_HOLD_MS);
    };
    const keyUp = (event: KeyboardEvent) => {
      if (held.delete(event.code) && !held.size) release();
    };
    const pointerDown = (event: PointerEvent) => {
      cancel();
      pressing = event.button === 0;
      if (!held.size) return;
      if (!event.shiftKey) release();
      else if (event.target instanceof Element && event.target.closest(".kbmap [data-key]")) latest.current.onKeep();
    };
    const pointerMove = (event: PointerEvent) => {
      if (held.size && !event.shiftKey) release();
    };
    const pointerEnd = () => {
      pressing = false;
    };
    const focusIn = (event: FocusEvent) => {
      if (held.size && busyAt(event.target)) release();
    };
    const blur = () => {
      pressing = false;
      release();
    };
    window.addEventListener("keydown", keyDown, true);
    window.addEventListener("keyup", keyUp, true);
    window.addEventListener("pointerdown", pointerDown, true);
    window.addEventListener("pointermove", pointerMove, true);
    window.addEventListener("pointerup", pointerEnd, true);
    window.addEventListener("pointercancel", pointerEnd, true);
    window.addEventListener("focusin", focusIn);
    window.addEventListener("blur", blur);
    return () => {
      window.removeEventListener("keydown", keyDown, true);
      window.removeEventListener("keyup", keyUp, true);
      window.removeEventListener("pointerdown", pointerDown, true);
      window.removeEventListener("pointermove", pointerMove, true);
      window.removeEventListener("pointerup", pointerEnd, true);
      window.removeEventListener("pointercancel", pointerEnd, true);
      window.removeEventListener("focusin", focusIn);
      window.removeEventListener("blur", blur);
      release();
    };
  }, []);
}
