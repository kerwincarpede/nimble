import type { ManagementStatus } from "./api";
import { moveKeyText } from "./moveKeys";
import type { FollowsFocus, TilingSettings } from "./tiling";

export const FOLLOWS_FOCUS: { value: FollowsFocus; label: string; hint: string }[] = [
  { value: "off", label: "Never", hint: "The pointer stays where you leave it." },
  { value: "display", label: "To another display", hint: "When focus moves to a window on another display, the pointer goes with it." },
  { value: "window", label: "Always", hint: "When anything but the pointer moves the focus, such as a key, a command or a closing window, the pointer goes to that window." },
];

const STUCK = "This desktop doesn’t let Nimble move the pointer.";

export function followsFocus(tiling: TilingSettings | null | undefined): FollowsFocus {
  const value = tiling?.pointer?.followsFocus;
  return FOLLOWS_FOCUS.some((choice) => choice.value === value) ? value as FollowsFocus : "off";
}

export function pointerUnavailable(status: ManagementStatus): string | undefined {
  return status.capabilities?.pointer === false ? status.pointerUnavailable ?? STUCK : undefined;
}

export function mouseSummary(tiling: TilingSettings | null | undefined, status: ManagementStatus, macos: boolean, wayland = false): string {
  if (status.moveDragRefused && !wayland) return "Move key held by the desktop";
  const key = wayland ? "Off" : moveKeyText(tiling?.pointer, macos);
  if (pointerUnavailable(status) || followsFocus(tiling) === "off") return `Move key: ${key}`;
  return key === "Off" ? "Pointer follows focus" : `${key} · Pointer follows`;
}
