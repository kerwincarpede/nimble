import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { readKeyLayout } from "../app/keyLayout";
import { runtime } from "../runtime/api";
import type { Platform } from "../runtime/types";
import { ACTIVATE_EVENT, ERROR_EVENT, MENU_LOOK_EVENT, MENU_SETTINGS_EVENT, NATIVE_INPUT_EVENT, leader as request } from "./api";
import { DEFAULT_MENU_SETTINGS, type MenuLook, type MenuSettings } from "./menuSettings";
import Overlay from "./Overlay";
import { newLeader, type Activation, type Leader, type NativeMenuError, type NativeMenuEvent, type NativeMenuInput } from "./types";

interface MenuSnapshot {
  leader: Leader;
  revision?: string;
  path: string[];
  activation: number;
  capture?: number;
  error?: string;
}

function usable(settings: MenuSettings | null | undefined): MenuSettings {
  return settings && typeof settings === "object" ? { ...DEFAULT_MENU_SETTINGS, ...settings } : DEFAULT_MENU_SETTINGS;
}

export default function OverlayWindow() {
  const [system, setSystem] = useState<Platform | null>(null);
  const platform = system ?? "macos";
  const [menu, setMenu] = useState<MenuSnapshot>(() => ({ leader: newLeader("Leader"), path: [], activation: 0 }));
  const [settings, setSettings] = useState<MenuSettings>(DEFAULT_MENU_SETTINGS);
  const [look, setLook] = useState<MenuLook | null>(null);
  const [events, setEvents] = useState<NativeMenuEvent[]>([]);
  const current = events.find(({ capture }) => capture === menu.capture);
  const consume = useCallback((input: NativeMenuInput) => {
    setEvents((pending) => pending.filter((event) => event.input !== input));
  }, []);

  useEffect(() => {
    runtime({ kind: "platform" }).then(setSystem).catch(() => {});
  }, []);

  useEffect(() => {
    if (system !== "macos") return;
    const read = () => void readKeyLayout().catch(() => {});
    read();
    window.addEventListener("focus", read);
    return () => window.removeEventListener("focus", read);
  }, [system]);

  useEffect(() => {
    document.documentElement.classList.add("overlay-window");
    return () => document.documentElement.classList.remove("overlay-window");
  }, []);

  useEffect(() => {
    request({ kind: "menuSettings" }).then((loaded) => setSettings(usable(loaded))).catch(() => {});
    const stop = listen<MenuSettings>(MENU_SETTINGS_EVENT, (event) => setSettings(usable(event.payload)));
    // The look arrives just before each menu, so the first frame wears it.
    let heard = false;
    const looks = listen<MenuLook>(MENU_LOOK_EVENT, ({ payload }) => {
      heard = true;
      setLook(payload);
    });
    request({ kind: "menuLook" }).then((loaded) => { if (!heard) setLook(loaded); }).catch(() => {});
    return () => {
      void stop.then((unlisten) => unlisten()).catch(() => {});
      void looks.then((unlisten) => unlisten()).catch(() => {});
    };
  }, []);

  useEffect(() => {
    let latest = 0;
    let activation = 0;
    let fromActivation = false;
    let listening = true;
    let openCapture: number | undefined;
    let loadedKeys = 0;
    const open = (payload: Activation, keys: NativeMenuEvent[] = []) => {
      // Loading and the event can both deliver the same menu.
      if (payload.capture !== undefined && payload.capture === openCapture) return;
      openCapture = payload.capture;
      loadedKeys = keys.length;
      activation += 1;
      fromActivation = true;
      latest += 1;
      setEvents((pending) => [
        ...keys,
        ...pending.filter(({ capture, seq, input }) => capture === payload.capture && (input.kind !== "key" || (seq ?? Infinity) > keys.length)),
      ]);
      setMenu({ leader: payload.leader, revision: payload.revision, path: payload.path ?? [], activation, capture: payload.capture });
    };
    const refresh = () => {
      if (fromActivation || !listening) return;
      const asked = ++latest;
      const at = activation;
      request({ kind: "load" })
        .then((loaded) => {
          if (asked !== latest) return;
          if (loaded.activation) {
            open(loaded.activation, loaded.keys);
            return;
          }
          const first = loaded.config.leaders[0];
          if (first) setMenu({ leader: first, revision: loaded.revision, path: [], activation: at });
        })
        .catch(() => {});
    };
    const input = listen<NativeMenuEvent>(NATIVE_INPUT_EVENT, ({ payload }) => {
      if (payload.input.kind === "key" && payload.capture === openCapture && (payload.seq ?? Infinity) <= loadedKeys) return;
      setEvents((pending) => [...pending.slice(-63), payload]);
    });
    const errors = listen<string | NativeMenuError>(ERROR_EVENT, ({ payload }) => {
      if (typeof payload === "string") return;
      activation += 1;
      const at = activation;
      latest += 1;
      fromActivation = true;
      const capture = payload.capture ?? undefined;
      openCapture = capture;
      loadedKeys = 0;
      setEvents((pending) => pending.filter((event) => event.capture === capture));
      setMenu((previous) => ({ ...previous, activation: at, capture, error: payload.message }));
    });
    const stop = listen<Activation | null | undefined>(ACTIVATE_EVENT, (event) => {
      const payload = event.payload;
      if (payload && typeof payload === "object" && "leader" in payload) {
        open(payload);
      } else {
        activation += 1;
        fromActivation = false;
        refresh();
      }
    });
    // Load once the listeners work, so a menu that opens meanwhile arrives either way.
    void Promise.allSettled([input, errors, stop]).then(refresh);
    window.addEventListener("focus", refresh);
    return () => {
      listening = false;
      latest += 1;
      window.removeEventListener("focus", refresh);
      void errors.then((unlisten) => unlisten()).catch(() => {});
      void input.then((unlisten) => unlisten()).catch(() => {});
      void stop.then((unlisten) => unlisten()).catch(() => {});
    };
  }, []);
  return <Overlay key={menu.activation} leader={menu.leader} platform={platform} revision={menu.revision} initialPath={menu.path} settings={settings} look={look} capture={menu.capture} initialError={menu.error} nativeInput={current?.input} consume={consume} nativeGlass={system === "macos"} />;
}
