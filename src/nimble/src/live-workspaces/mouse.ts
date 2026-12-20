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

export const DEFAULT_FOCUS_DELAY = 150;
export const MAX_FOCUS_DELAY = 1000;

export function focusFollows(tiling: TilingSettings | null | undefined): boolean {
  return tiling?.pointer?.focusFollows === true;
}

export function focusDelay(tiling: TilingSettings | null | undefined): number {
  const delay = tiling?.pointer?.delay;
  return typeof delay === "number" ? Math.min(Math.max(delay, 0), MAX_FOCUS_DELAY) : DEFAULT_FOCUS_DELAY;
}

/** Each Wayland desktop's own focus-follows-mouse setting, as one line to copy. */
export function desktopFocusSetting(compositor: "sway" | "kde" | "hyprland" | undefined): { where: string; line: string } {
  switch (compositor) {
    case "sway": return { where: "Add this line to your Sway config:", line: "focus_follows_mouse yes" };
    case "hyprland": return { where: "Add this line to your Hyprland config:", line: "input:follow_mouse = 1" };
    case "kde": return { where: "Run this, or choose Focus follows mouse in Window Behaviour in KDE Plasma’s settings:", line: "kwriteconfig6 --file kwinrc --group Windows --key FocusPolicy FocusFollowsMouse" };
    default: return { where: "Run this to make GNOME focus the window under the pointer:", line: "gsettings set org.gnome.desktop.wm.preferences focus-mode 'sloppy'" };
  }
}
