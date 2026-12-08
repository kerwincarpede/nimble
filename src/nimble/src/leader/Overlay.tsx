import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useEffectEvent, useLayoutEffect, useRef, useState, type KeyboardEvent, type CSSProperties } from "react";
import { keyLabel } from "../app/keys";
import type { Platform } from "../runtime/types";
import { ACTIVATE_EVENT, ERROR_EVENT, leader as request } from "./api";
import { menuKeyOf, keyText } from "./menuKeys";
import { DEFAULT_MENU_SETTINGS, effectiveMotion, type MenuSettings } from "./menuSettings";
import { breadcrumbs, isModifierKey, itemsAt, step } from "./navigation";
import MenuBody, { type MenuView } from "./OverlayStyles";
import { leaderName, type Activation, type Leader, type NativeMenuError, type NativeMenuInput } from "./types";
import "./overlay.css";

interface Props {
  leader: Leader;
  platform: Platform;
  revision?: string;
  initialPath?: string[];
  settings?: MenuSettings;
  capture?: number;
  initialError?: string;
  nativeInput?: NativeMenuInput;
  consume?: (input: NativeMenuInput) => void;
}

const FLASH_MS = 140;

export default function Overlay({ leader, platform, revision, initialPath, settings = DEFAULT_MENU_SETTINGS, capture, initialError, nativeInput, consume }: Props) {
  const motion = effectiveMotion(settings.motion);
  const [path, setPath] = useState<string[]>(() => initialPath ?? []);
  const [helpShown, setHelpShown] = useState(false);
  const [feedback, setFeedback] = useState<string | null>(initialError ?? null);
  const [typed, setTyped] = useState(0);
  const [firing, setFiring] = useState<string | null>(null);
  const [reporting, setReporting] = useState(initialError !== undefined);
  const root = useRef<HTMLDivElement>(null);
  const pressedChoice = useRef<{ button: HTMLButtonElement; path: string[] } | null>(null);
  const focus = useCallback(() => {
    if (capture === undefined) root.current?.focus();
  }, [capture]);

  const reset = useCallback((nextPath: string[] = []) => {
    setPath(nextPath);
    setFeedback(null);
    setHelpShown(false);
    setReporting(false);
    setFiring(null);
  }, []);

  useLayoutEffect(focus, [focus]);

  useEffect(() => {
    const stops = [
      listen<Partial<Activation> | null | undefined>(ACTIVATE_EVENT, (event) => {
        // OverlayWindow opens a captured menu, and ignores one it already shows.
        if (event.payload?.capture !== undefined) return;
        reset(event.payload?.path ?? []);
        focus();
      }),
      listen<string | NativeMenuError>(ERROR_EVENT, (event) => {
        if (typeof event.payload !== "string") return;
        setFeedback(event.payload);
        setReporting(true);
        focus();
      }),
    ];
    return () => {
      for (const stop of stops) void stop.then((unlisten) => unlisten()).catch(() => {});
    };
  }, [reset, focus]);

  useEffect(() => {
    if (leader.helpMode !== "delayed" || helpShown) return;
    const timer = setTimeout(() => setHelpShown(true), leader.helpDelayMs);
    return () => clearTimeout(timer);
  }, [leader.helpMode, leader.helpDelayMs, helpShown, typed]);

  const run = (keys: string[], label: string) => {
    setFiring(keys[keys.length - 1]);
    setFeedback(`Opening ${label}`);
    const send = () => {
      reset();
      request({
        kind: "run", leaderId: leader.id, keys,
        ...(revision ? { revision } : {}),
        ...(capture === undefined ? {} : { capture }),
      }).catch((error: unknown) => {
        setFeedback(String(error));
        if (capture !== undefined) setReporting(true);
      });
    };
    if (motion !== "lively") send();
    else setTimeout(send, FLASH_MS);
  };

  const press = (key: string) => {
    if (reporting) {
      if (key === "Escape" || key === "Backspace") {
        reset();
        void request(capture === undefined ? { kind: "dismiss" } : { kind: "dismiss", capture }).catch(() => {});
      }
      return;
    }
    if (firing) return;
    setTyped((n) => n + 1);
    const next = step(leader.items, path, key);
    switch (next.kind) {
      case "enter":
      case "up":
        setPath(next.path);
        setFeedback(null);
        break;
      case "help":
        setHelpShown(true);
        break;
      case "unknown":
        setFeedback(`Nothing on ${keyText(next.key, platform)}`);
        if (motion === "lively" && typeof root.current?.animate === "function") {
          root.current.animate(
            [{ transform: "none" }, { transform: "translateX(-5px)" }, { transform: "translateX(4px)" }, { transform: "translateX(-2px)" }, { transform: "none" }],
            { duration: 280, easing: "cubic-bezier(.3,.7,.1,1)" },
          );
        }
        break;
      case "cancel":
        reset();
        void request(capture === undefined ? { kind: "dismiss" } : { kind: "dismiss", capture }).catch(() => {});
        break;
      case "run":
        run(next.keys, next.label);
        break;
    }
  };

  const applyNativeInput = useEffectEvent((input: NativeMenuInput) => {
    if (input.kind === "key") press(input.key);
    else {
      const button = document.elementFromPoint(input.x * window.innerWidth, input.y * window.innerHeight)?.closest("button");
      if (input.down) {
        pressedChoice.current = button && root.current?.contains(button) ? { button, path } : null;
      } else {
        const pressed = pressedChoice.current;
        pressedChoice.current = null;
        if (pressed && pressed.button === button && pressed.path === path && root.current?.contains(button)) {
          pressed.button.click();
        }
      }
    }
    consume?.(input);
  });

  useEffect(() => {
    if (!nativeInput) return;
    let listening = true;
    queueMicrotask(() => {
      if (listening) applyNativeInput(nativeInput);
    });
    return () => { listening = false; };
  }, [nativeInput]);

  const onKey = (event: KeyboardEvent) => {
    if (capture !== undefined) return;
    event.preventDefault();
    const key = isModifierKey(event.key) ? null : menuKeyOf(event, platform);
    if (key) press(key);
  };

  const showing = !reporting && (leader.helpMode === "always" || (leader.helpMode !== "never" && helpShown));
  const answering = reporting || (feedback !== null && firing === null);
  const seen = showing || answering;
  useEffect(() => {
    if (seen) void request({ kind: "reveal" }).catch(() => {});
  }, [seen]);
  const items = itemsAt(leader.items, path) ?? [];
  const crumbs = [leaderName(leader), ...breadcrumbs(leader.items, path)];
  const trigger = leader.trigger.key
    ? `${leader.trigger.mode === "tap" ? "Tap " : leader.trigger.mode === "hold" ? "Hold " : ""}${keyLabel(leader.trigger.key, platform)}`
    : "";

  const view: MenuView = { items, crumbs, trigger, feedback, showing, reporting, firing, platform, press };
  const style = settings.style;

  return (
    <div
      ref={root}
      className={`ov glass s-${style} m-${motion}`}
      style={{ "--ov-radius": `${settings.roundness}px`, "--ov-alpha": `${(100 - settings.seeThrough) / 100}` } as CSSProperties}
      data-motion={motion}
      data-style={style}
      role="dialog"
      aria-label={`${leaderName(leader)} leader menu`}
      tabIndex={-1}
      onKeyDown={onKey}
    >
      <MenuBody style={style} view={view} />
    </div>
  );
}
