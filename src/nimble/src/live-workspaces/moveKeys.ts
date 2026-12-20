import type { DesktopMoveDragModifier, MoveDragModifier, PointerSettings } from "./tiling";

export const MAC_KEYS: { value: MoveDragModifier; label: string }[] = [
  { value: "control-option", label: "⌃ ⌥" },
  { value: "command-option", label: "⌘ ⌥" },
  { value: "option", label: "⌥" },
  { value: "off", label: "Off" },
];

export const DESKTOP_KEYS: { value: DesktopMoveDragModifier; label: string }[] = [
  { value: "off", label: "Off" },
  { value: "alt", label: "Alt" },
  { value: "super", label: "Super" },
  { value: "alt-shift", label: "Alt Shift" },
];

export function moveKeyText(pointer: PointerSettings | undefined, macos: boolean): string {
  const value = macos ? pointer?.moveDragModifier ?? "control-option" : pointer?.desktopMoveDragModifier ?? "off";
  return [...MAC_KEYS, ...DESKTOP_KEYS].find((option) => option.value === value)?.label ?? "Off";
}
