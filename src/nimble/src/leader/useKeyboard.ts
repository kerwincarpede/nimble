import { useSyncExternalStore } from "react";
import { saveSetting, setting, subscribeSettings } from "../runtime/settingStore";
import type { Platform } from "../runtime/types";
import { keyboardFor, type Keyboard } from "./layout";

function stored(): string | null {
  const value = setting("keyboard");
  return typeof value === "string" ? value : null;
}

export function useKeyboard(platform: Platform): [Keyboard, (keyboard: Keyboard) => Promise<void>] {
  const keyboard = useSyncExternalStore(subscribeSettings, stored);
  return [keyboardFor(platform, keyboard), (next: Keyboard) => saveSetting("keyboard", next)];
}
