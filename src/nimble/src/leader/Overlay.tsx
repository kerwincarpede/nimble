import { listen } from "@tauri-apps/api/event";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import { useCallback, useEffect, useEffectEvent, useLayoutEffect, useRef, useState, type KeyboardEvent, type CSSProperties } from "react";
import { characterOf } from "../app/keys";
import { useReducedMotion } from "../app/motion";
import type { Platform } from "../runtime/types";
import { ACTIVATE_EVENT, ERROR_EVENT, leader as request } from "./api";
import { isReservedKey, keyCap, latinKeyOf, letterPlace, menuKeyOf } from "./menuKeys";
import { boundsOf, changeMenu, closeMenu, leaveMs, leavingFor, openMenu, resizing, revealHelp, shake, stopResize, themeCurve, type Bounds, type Leaving } from "./menuMotion";
import { placePanel } from "./menuPlace";
import { DEFAULT_MENU_SETTINGS, menuDress, type MenuLook, type MenuSettings } from "./menuSettings";
import { breadcrumbs, isModifierKey, itemsAt, step } from "./navigation";
import { itemAt } from "./keymap";
import PairsPanel from "./PairsPanel";
import SnippetsPanel from "./SnippetsPanel";
import { leaderName, type Activation, type Leader, type NativeMenuError, type NativeMenuInput } from "./types";
import { useHeldKeys } from "./useHeldKeys";
import { MOVES, useSnippetSelector } from "./useSnippetSelector";
import { useMenuGlass } from "./useMenuGlass";
import "../bar/themes/folio-font.css";
import "../bar/themes/themed.css";
import "./overlay.css";

interface Props {
  leader: Leader;
  platform: Platform;
  revision?: string;
  initialPath?: string[];
  settings?: MenuSettings;
  look?: MenuLook | null;
  capture?: number;
  initialError?: string;
  nativeInput?: NativeMenuInput;
  consume?: (input: NativeMenuInput) => void;
  /** Whether macOS draws glass behind the menu. */
  nativeGlass?: boolean;
}

const SELECTOR_KEYS = new Set(["Escape", "Enter", "Backspace", ...MOVES]);
const MISS_MS = 1600;
const FAILED_MS = 4200;

export default function Overlay({ leader, platform, revision, initialPath, settings = DEFAULT_MENU_SETTINGS, look = null, capture, initialError, nativeInput, consume, nativeGlass = false }: Props) {
  const motion = useReducedMotion() ? "off" : settings.motion;
  const stillHeld = useHeldKeys(platform);
  const [path, setPath] = useState<string[]>(() => initialPath ?? []);
  const [helpShown, setHelpShown] = useState(false);
  const [feedback, setFeedback] = useState<string | null>(initialError ?? null);
  const [typed, setTyped] = useState(0);
  const [firing, setFiring] = useState<string | null>(null);
  const [leaving, setLeaving] = useState<Leaving | null>(null);
  const [opened, setOpened] = useState(0);
  const [reporting, setReporting] = useState(initialError !== undefined);
  const root = useRef<HTMLDivElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const midway = useRef<Bounds | null>(null);
  const before = useRef<{ opened: number; depth: number; loaded: boolean; waiting: boolean; bounds: Bounds } | null>(null);
  const rootScroll = useRef(0);
  const leaveTimer = useRef<number | undefined>(undefined);
  const pressedChoice = useRef<{ button: HTMLButtonElement; path: string[] } | null>(null);
  const selecting = !reporting && itemAt(leader.items, path)?.type === "snippets";
  const snippets = useSnippetSelector(selecting ? `${opened} ${path.join(" ")}` : null);
  const loaded = snippets.selector !== null || snippets.error !== null;
  const focus = useCallback(() => {
    if (capture === undefined) (root.current?.querySelector<HTMLElement>(".ov-find") ?? root.current)?.focus();
  }, [capture]);

  const interrupt = useCallback(() => window.clearTimeout(leaveTimer.current), []);

  const reset = useCallback((nextPath: string[] = []) => {
    interrupt();
    setPath(nextPath);
    setFeedback(null);
    setHelpShown(false);
    setReporting(false);
    setFiring(null);
    setLeaving(null);
    setOpened((count) => count + 1);
  }, [interrupt]);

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
        reset();
        setFeedback(event.payload);
        setReporting(true);
        focus();
      }),
    ];
    return () => {
      for (const stop of stops) void stop.then((unlisten) => unlisten()).catch(() => {});
    };
  }, [reset, focus]);

  useEffect(() => interrupt, [interrupt]);

  useEffect(() => {
    if (leader.helpMode !== "delayed" || helpShown) return;
    const timer = setTimeout(() => setHelpShown(true), leader.helpDelayMs);
    return () => clearTimeout(timer);
  }, [leader.helpMode, leader.helpDelayMs, helpShown, typed]);

  const { theme, tokens, alpha, roundness } = menuDress(look, settings);
  const skin = theme.id;
  const place = look?.place ?? settings.place;
  const anchor = look?.anchor ?? null;

  /** Plays the menu's exit. What closes it is already sent, so the keyboard is free while it plays. */
  const leave = (kind: Leaving, sent: Promise<unknown>) => {
    void sent.catch(() => {});
    setLeaving(kind);
    if (panel.current) closeMenu(panel.current, skin, motion, kind);
    const finish = () => {
      sent.catch((error: unknown) => {
        reset();
        if (kind === "close") return;
        setFeedback(String(error));
        if (capture !== undefined) setReporting(true);
      });
    };
    const wait = leaveMs(skin, motion, kind);
    if (wait) leaveTimer.current = window.setTimeout(finish, wait);
    else finish();
  };

  const dismiss = () => leave("close", request({ kind: "dismiss", ...(capture === undefined ? {} : { capture }), leaveMs: leaveMs(skin, motion, "close") }));

  const run = (keys: string[]) => {
    const key = keys[keys.length - 1];
    setFiring(key);
    setFeedback(null);
    const item = itemsAt(leader.items, path)?.find((item) => item.key === key);
    const named = { leaderId: leader.id, keys, ...(revision ? { revision } : {}) };
    // A Bench's plate drops from the bar as its key goes down. The run keeps behind it.
    const caught = item?.type === "workspace" || item?.type === "bench"
      ? request({ kind: "handOff", ...named, at: Date.now() }).catch(() => {})
      : null;
    const kind = leavingFor(item);
    const send = () => request({ kind: "run", ...named, ...(capture === undefined ? {} : { capture }), leaveMs: leaveMs(skin, motion, kind) });
    leave(kind, caught ? caught.then(send) : send());
  };

  const paste = (name: string) => {
    if (leaving) return;
    setFiring(name);
    setFeedback(null);
    leave("fire", request({ kind: "pasteSnippet", name, ...(capture === undefined ? {} : { capture }), leaveMs: leaveMs(skin, motion, "fire") }));
  };

  const create = (name: string) => {
    if (leaving) return;
    setFeedback(null);
    leave("fire", request({ kind: "newSnippet", name, ...(capture === undefined ? {} : { capture }) }));
  };

  const back = () => {
    if (leaving) return;
    if (!path.length) return dismiss();
    setPath(path.slice(0, -1));
    setFeedback(null);
    if (capture === undefined) root.current?.focus();
  };

  const pressSnippets = (key: string): boolean => {
    if (leaving) return true;
    const next = snippets.press(key);
    if (next.kind === "paste") paste(next.name);
    else if (next.kind === "new") create(next.name);
    else if (next.kind === "back") back();
    else if (next.kind === "close") dismiss();
    return next.kind !== "ignored";
  };

  const { due } = snippets;
  const pasteDue = useEffectEvent(paste);
  useEffect(() => {
    if (due === null) return;
    let wanted = true;
    queueMicrotask(() => {
      if (wanted) pasteDue(due);
    });
    return () => { wanted = false; };
  }, [due]);

  const press = (key: string, latin?: string | null) => {
    if (leaving) return;
    if (reporting) {
      if (key === "Escape" || key === "Backspace") dismiss();
      return;
    }
    if (selecting) {
      pressSnippets(key);
      return;
    }
    setTyped((n) => n + 1);
    const next = step(leader.items, path, key, latin);
    switch (next.kind) {
      case "enter":
      case "up":
        if (!path.length) rootScroll.current = panel.current?.querySelector(".ov-keys")?.scrollTop ?? 0;
        setPath(next.path);
        setFeedback(null);
        break;
      case "help":
        setHelpShown(true);
        break;
      case "unknown":
        setFeedback(`No key for ${keyCap(next.key, platform)}`);
        break;
      case "cancel":
        dismiss();
        break;
      case "run":
        run(next.keys);
        break;
    }
  };

  const applyNativeInput = useEffectEvent((input: NativeMenuInput) => {
    if (input.kind === "key" && !(selecting && input.accent)) press(input.key === "Shift+Tab" && !selecting ? "Tab" : input.key, latinKeyOf(input.key, input.latin));
    else if (input.kind === "pointer") {
      const hit = document.elementFromPoint(input.x * window.innerWidth, input.y * window.innerHeight);
      const button = hit?.closest("button");
      if (input.down && hit && hit === root.current) press("Escape");
      else if (input.down) {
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
    if (selecting) {
      if (event.nativeEvent.isComposing) return;
      const typing = event.target instanceof HTMLInputElement;
      const held = stillHeld(event);
      if (!snippets.filter && held && !MOVES.has(event.key)) event.preventDefault();
      else if (SELECTOR_KEYS.has(event.key) ? event.key !== "Backspace" || !typing || !snippets.filter : !typing && !event.ctrlKey && !event.metaKey && !event.altKey) {
        if (pressSnippets(event.key === "Tab" && event.shiftKey ? "Shift+Tab" : event.key)) event.preventDefault();
      }
      return;
    }
    event.preventDefault();
    if (stillHeld(event)) return;
    const key = isModifierKey(event.key) ? null : menuKeyOf(event, platform);
    const plain = platform === "macos" && event.altKey ? characterOf(event.code, event.shiftKey) : null;
    const latin = (typed: string) => latinKeyOf(typed, letterPlace(event.code), event.shiftKey);
    const has = (wanted: string | null) => items.some((item) => item.key === wanted);
    if (plain && !has(key) && (has(plain) || has(latin(plain)) || isReservedKey(plain))) press(plain, latin(plain));
    else if (key) press(key, plain ? null : latin(key));
  };

  const items = itemsAt(leader.items, path) ?? [];
  const showing = !reporting && (selecting || leader.helpMode === "always" || (leader.helpMode !== "never" && helpShown));
  const waiting = !reporting && !showing && items.length > 0;
  const answering = reporting || feedback !== null;
  const seen = showing || answering;
  useEffect(() => {
    if (seen) void request({ kind: "reveal" }).catch(() => {});
  }, [seen, opened]);

  // Each pressed key restarts the miss, so the same answer shakes again.
  useEffect(() => {
    if (feedback === null || reporting) return;
    const missed = feedback.startsWith("No key for ");
    if (missed) shake(panel.current?.querySelector(".ov-feedback") ?? null, motion);
    const timer = setTimeout(() => setFeedback(null), missed ? MISS_MS : FAILED_MS);
    return () => clearTimeout(timer);
  }, [feedback, reporting, motion, typed]);

  useLayoutEffect(() => {
    const canvas = root.current;
    const surface = panel.current;
    if (!canvas || !surface) return;
    const settle = () => {
      const short = surface.hasAttribute("data-short");
      surface.removeAttribute("data-short");
      placePanel(canvas, surface, place, anchor);
      surface.toggleAttribute("data-short", short);
    };
    // A resize in progress already ends in the right place, and its size is not the panel's own.
    midway.current = null;
    if (before.current?.depth !== path.length || before.current.loaded !== loaded) {
      if (resizing(surface)) midway.current = boundsOf(surface);
      stopResize(surface);
    }
    if (!resizing(surface)) settle();
    const resettle = () => {
      stopResize(surface);
      settle();
    };
    window.addEventListener("resize", resettle);
    return () => window.removeEventListener("resize", resettle);
  });

  useLayoutEffect(() => {
    const surface = panel.current;
    if (!surface || leaving) return;
    const last = before.current;
    const now = { opened, depth: path.length, loaded, waiting, bounds: boundsOf(surface) };
    before.current = now;
    if (!last || last.opened !== opened) {
      openMenu(surface, skin, motion, place, anchor?.[0], waiting, showing);
    } else if (last.depth !== path.length) {
      changeMenu(surface, skin, motion, midway.current ?? last.bounds, path.length > last.depth);
      const keys = surface.querySelector(".ov-keys");
      if (keys) keys.scrollTop = path.length ? 0 : rootScroll.current;
    } else if (selecting && !last.loaded && loaded) {
      changeMenu(surface, skin, motion, midway.current ?? last.bounds, true);
    } else if (last.waiting && !waiting) {
      revealHelp(surface, skin, motion);
    }
  }, [opened, path, selecting, loaded, waiting, showing, leaving, skin, motion, place, anchor]);

  useMenuGlass(root, nativeGlass && alpha < 1);

  return (
    <div
      ref={root}
      className={`ov themed sk-${skin} m-${motion}`}
      style={{ ...tokens, "--alpha": String(alpha), "--round": `${roundness}px`, "--curve": themeCurve(skin) } as CSSProperties}
      data-motion={motion}
      data-leaving={leaving ?? undefined}
      role="dialog"
      aria-label={`${leaderName(leader)} leader menu`}
      tabIndex={-1}
      onKeyDown={onKey}
      // The window is wider than the panel, so a press beside it closes the menu.
      onPointerDown={(event) => { if (capture === undefined && event.target === event.currentTarget) press("Escape"); }}
    >
      {selecting ? (
        <SnippetsPanel
          panel={panel}
          shown={snippets}
          captured={capture !== undefined}
          firing={firing}
          skin={skin}
          platform={platform}
          onBack={back}
          onPaste={paste}
          onNew={create}
        />
      ) : <PairsPanel
        panel={panel}
        items={items}
        crumbs={[leaderName(leader), ...breadcrumbs(leader.items, path)]}
        feedback={feedback}
        waiting={waiting}
        helpMode={leader.helpMode}
        reporting={reporting}
        firing={firing}
        skin={skin}
        platform={platform}
        press={press}
      />}
    </div>
  );
}
