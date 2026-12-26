import type { ManagementStatus } from "./api";
import { plural } from "./page";

export interface StripState {
  shape: "on" | "off" | "paused" | "working" | "attention";
  heading: string;
  reason: string;
  primary?: "enable" | "resume" | "recover" | "permissions" | "code";
}

export function otherManager(conflict: string | null | undefined): string | null {
  return conflict && !conflict.startsWith("Cannot ") ? conflict : null;
}

export function conflictNotice(conflict: string): string {
  const name = otherManager(conflict);
  return name
    ? `Window management is off because ${name} is running.`
    : "Window management is off because another window manager may be running.";
}

export const SHAPES: Record<StripState["shape"], string> = { on: "●", off: "○", paused: "‖", working: "◌", attention: "⚠" };

/** GNOME Wayland, with Nimble's extension not set up, off or not answering. */
export function gnomeExtensionOff(status: ManagementStatus): boolean {
  return status.access === "gnomeExtension"
    && (status.ownership === "unsupported" || status.ownership === "permissionRequired" || status.permission === false);
}

export function compositorSilent(status: ManagementStatus): boolean {
  return status.access === "compositor"
    && (status.ownership === "permissionRequired" || status.permission === false);
}

export function stripState(status: ManagementStatus, empty: boolean, desktop = "Your desktop"): StripState {
  const managing = status.ownership === "manager";
  if (compositorSilent(status)) {
    return {
      shape: "attention", heading: `${desktop} isn’t answering Nimble`,
      reason: "Nimble tries again every few seconds. Nothing moves until it answers.",
    };
  }
  // Turning the extension off already put every window back, so say what
  // is missing rather than wait for windows.
  if (gnomeExtensionOff(status)) {
    return {
      shape: "attention", heading: "Nimble’s GNOME extension is off", primary: "permissions",
      reason: "Nimble needs it to see and move windows. Turn it on in Settings or in GNOME’s Extensions app. Nothing moves until it’s on.",
    };
  }
  if (status.workspaceMode === "recoveryPending") {
    return {
      shape: "attention", heading: "Waiting for windows to come back", primary: "recover",
      reason: status.recoveryError ?? "Nimble won’t place windows until they do. It retries after a display or permission change.",
    };
  }
  if (status.recoveryError) {
    return { shape: "attention", heading: "Some windows couldn’t come back", reason: `${status.recoveryError} Their frames are still saved.`, primary: "recover" };
  }
  if (status.ownership === "permissionRequired" || status.permission === false) {
    return { shape: "attention", heading: "Needs Accessibility access", reason: "macOS must allow Nimble to move windows. Nothing moves until it does.", primary: "permissions" };
  }
  if (status.ownership === "conflict" || status.conflict) {
    const name = otherManager(status.conflict);
    return {
      shape: "attention", heading: name ? `${name} is running` : "Another window manager may be running", primary: "enable",
      reason: `Nimble keeps window management off so the two don’t move the same windows. Quit ${name ?? "it"}, then turn window management on.`,
    };
  }
  const settings = status.tilingError ?? status.workspaceError;
  if (settings && status.enabled) {
    return { shape: "attention", heading: "The configuration has a problem", reason: `${settings} Using the last settings that worked.`, primary: "code" };
  }
  if (status.ownership === "workspaceRecipe") {
    return { shape: "working", heading: "A Bench is placing windows", reason: "Tiling waits until it finishes." };
  }
  if (managing && status.paused) {
    return {
      shape: "paused", heading: "Paused", primary: "resume",
      reason: "Windows stay where they are and hidden windows are back. Workspace and window keys wait until you resume. Events keep running.",
    };
  }
  if (managing) {
    const hidden = (status.workspaces ?? []).reduce((count, workspace) => count + workspace.parked, 0);
    const reason = empty ? "Each display tiles its windows as one group. Add Workspaces to switch between groups."
      : status.workspaceMode === "isolated" && hidden ? `${hidden} ${hidden === 1 ? "window" : "windows"} hidden on other Workspaces`
        : `${plural(status.displays.length, "display")} · ${plural(status.tiledWindows ?? 0, "window")} tiled`;
    return { shape: "on", heading: "Managing windows", reason };
  }
  return {
    shape: "off", heading: "Window management is off", primary: "enable",
    reason: empty ? "With no Workspaces, each display tiles as one group." : "Nothing moves until you turn it on.",
  };
}
