import type { Platform } from "../runtime/types";
import { WINDOW_COMMANDS, WINDOW_NAMES, chordId, describe } from "./keyBindings";
import type { ShortcutValue, TilingSettings } from "./tiling";

/** The value that turns a binding Nimble sets up for you off. */
export const GESTURE_OFF = "off";

/** On a Mac, ⌃ ⌥ with the wheel steps through windows, like the move key it shares. */
export function gestureDefaults(platform: Platform): Record<string, string> {
  return platform === "macos" ? { "Control+Alt+WheelUp": "previous", "Control+Alt+WheelDown": "next" } : {};
}

export interface GestureBinding {
  chord: string;
  value: ShortcutValue;
  own: boolean;
}

/** The wheel and button bindings in effect, yours first, then the ones Nimble sets up you left alone. */
export function gestureBindings(settings: TilingSettings | null, platform: Platform): GestureBinding[] {
  const own = settings?.gestures ?? {};
  // `Ctrl+Option+WheelDown` takes the place of `Control+Alt+WheelDown`.
  const taken = new Set(Object.keys(own).map(chordId));
  const defaults = Object.entries(gestureDefaults(platform))
    .filter(([chord]) => !taken.has(chordId(chord)))
    .map(([chord, value]) => ({ chord, value: value as ShortcutValue, own: false }));
  return [...Object.entries(own).map(([chord, value]) => ({ chord, value, own: true })), ...defaults];
}

export const GESTURE_COMMANDS: { value: string; label: string }[] = [
  { value: "workspace-next", label: "Next Workspace" },
  { value: "workspace-previous", label: "Previous Workspace" },
  ...WINDOW_COMMANDS.map((command) => ({ value: command as string, label: WINDOW_NAMES[command] })),
  { value: GESTURE_OFF, label: "Off" },
];

export function gestureLabel(value: ShortcutValue): string {
  if (value === GESTURE_OFF) return "Off";
  return describe(value).replace(/^./, (first) => first.toUpperCase());
}
