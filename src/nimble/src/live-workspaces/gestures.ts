import type { Platform } from "../runtime/types";
import { WINDOW_COMMANDS, WINDOW_NAMES, chordId, describe } from "./keyBindings";
import type { ManagementStatus } from "./api";
import type { ShortcutValue, TilingSettings } from "./tiling";

/** The value that turns a binding Nimble sets up for you off. */
export const GESTURE_OFF = "off";

const OVERVIEW = "bar-panel overview";

/** Swipes follow the fingers; four up and down open and close the overview where the bar can take the keyboard. */
export function swipeDefaults(platform: Platform): Record<string, string> {
  const steps = { Swipe3Left: "next", Swipe3Right: "previous", Swipe4Left: "workspace-next", Swipe4Right: "workspace-previous" };
  return platform === "windows" ? steps : { ...steps, Swipe4Up: OVERVIEW, Swipe4Down: OVERVIEW };
}

export function isSwipe(chord: string): boolean {
  return /^swipe[34](left|right|up|down)$/i.test(chord.trim());
}

/** On a Mac, ⌃ ⌥ with the wheel steps through windows, like the move key it shares. Swipes are used only while they are on. */
export function gestureDefaults(platform: Platform): Record<string, string> {
  const wheel: Record<string, string> = platform === "macos" ? { "Control+Alt+WheelUp": "previous", "Control+Alt+WheelDown": "next" } : {};
  return { ...wheel, ...swipeDefaults(platform) };
}

export function swipesKept(status: ManagementStatus | undefined): Set<string> {
  return new Set(status?.swipesKept?.map(chordId));
}

export interface GestureBinding {
  chord: string;
  value: ShortcutValue;
  own: boolean;
}

export function gestureBindings(settings: TilingSettings | null, platform: Platform): GestureBinding[] {
  const own = settings?.gestures ?? {};
  // `Ctrl+Option+WheelDown` takes the place of `Control+Alt+WheelDown`.
  const mine = new Map(Object.entries(own).map(([chord, value]) => [chordId(chord), { chord, value, own: true }]));
  const defaults = Object.entries(gestureDefaults(platform)).map(([chord, value]) => {
    const id = chordId(chord);
    const changed = mine.get(id);
    mine.delete(id);
    return changed ?? { chord, value: value as ShortcutValue, own: false };
  });
  return [...mine.values(), ...defaults];
}

export const GESTURE_COMMANDS: { value: string; label: string }[] = [
  { value: "workspace-next", label: "Next Workspace" },
  { value: "workspace-previous", label: "Previous Workspace" },
  { value: OVERVIEW, label: "Workspaces overview" },
  ...WINDOW_COMMANDS.filter((command) => command !== OVERVIEW).map((command) => ({ value: command as string, label: WINDOW_NAMES[command] })),
  { value: GESTURE_OFF, label: "Off" },
];

export function gestureLabel(value: ShortcutValue): string {
  if (value === GESTURE_OFF) return "Off";
  return describe(value).replace(/^./, (first) => first.toUpperCase());
}
