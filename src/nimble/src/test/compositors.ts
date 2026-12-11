import type { Host } from "../app/platform";

export const SWAY: Host = {
  platform: "linux",
  wayland: false,
  waylandSession: true,
  compositor: { code: "sway", name: "Sway", ready: true, reason: null },
};

export const OLD_HYPRLAND: Host = {
  platform: "linux",
  wayland: true,
  waylandSession: true,
  compositor: { code: "hyprland", name: "Hyprland", ready: false, reason: "Nimble manages windows on Hyprland 0.55 or later with a Lua config. This is Hyprland 0.54." },
};
