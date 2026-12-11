import { createContext, useContext } from "react";
import type { BarSupport, Platform } from "../runtime/types";

export interface CompositorSupport {
  code: "sway" | "kde" | "hyprland";
  name: string;
  ready: boolean;
  reason: string | null;
}

export interface Host {
  platform: Platform;
  /** Nimble cannot place windows itself: a Wayland desktop that gives it no way to. */
  wayland: boolean;
  /** A Wayland session, even where Nimble places windows. */
  waylandSession?: boolean;
  compositor?: CompositorSupport | null;
  /** What the bar backend reported, once it has answered. */
  bar?: BarSupport;
}

/** Whether Wayland decides which keys Nimble hears: true on GNOME too, where
 * Nimble's extension places windows but doesn't watch keys. */
export function waylandKeys(host: Host): boolean {
  return host.waylandSession ?? host.wayland;
}

export function runsCompositorCommand(host: Host, bench: { waylandCommand?: unknown }): boolean {
  return host.wayland || (waylandKeys(host) && !!bench.waylandCommand);
}

/** Whether the bar can sit over a system menu bar that hides itself. Until
 * the backend answers, only macOS has one. */
export function hasMenuBar(host: Host): boolean {
  return host.bar?.menuBar ?? host.platform === "macos";
}

/** Whether this system shows the Workspace bar. Until the backend answers,
 * only macOS does. */
export function showsBar(host: Host): boolean {
  return host.bar?.showsBar ?? host.platform === "macos";
}

export const HostContext = createContext<Host>({ platform: "macos", wayland: false });

export function useHost(): Host {
  return useContext(HostContext);
}

export function hereName(platform: Platform): string {
  return { macos: "this Mac", windows: "this PC", linux: "this computer" }[platform];
}

export function fileManager(platform: Platform): string {
  return { macos: "Finder", windows: "File Explorer", linux: "Files" }[platform];
}

export function trayName(platform: Platform): string {
  return { macos: "menu bar", windows: "notification area", linux: "tray" }[platform];
}
