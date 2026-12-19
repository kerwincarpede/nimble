import type { ManagementStatus } from "./api";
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

export function mouseSummary(tiling: TilingSettings | null | undefined, status: ManagementStatus): string {
  if (pointerUnavailable(status)) return "Not available here";
  const chosen = followsFocus(tiling);
  return chosen === "off" ? "Pointer stays put" : `Pointer follows focus${chosen === "display" ? " to another display" : ""}`;
}
