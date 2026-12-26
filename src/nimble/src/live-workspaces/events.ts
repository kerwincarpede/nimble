import type { Platform } from "../runtime/types";
import type { HookName } from "./api";
import type { TilingSettings } from "./tiling";

export const EVENTS = [
  { hook: "workspaceChanged", field: "deskChanged", title: "When the focused Workspace changes", example: "workspace" },
  { hook: "focusChanged", field: "focusChanged", title: "When another window takes focus", example: "focus" },
] as const satisfies { hook: HookName; field: keyof NonNullable<TilingSettings["hooks"]>; title: string; example: "workspace" | "focus" }[];

export const HOOK_VARIABLES = ["NIMBLE_FOCUSED_WORKSPACE", "NIMBLE_PREVIOUS_WORKSPACE", "NIMBLE_FOCUSED_APP", "NIMBLE_FOCUSED_BUNDLE_ID"];

/** The shell Nimble runs event and action commands with on each system. */
export function shellName(platform: Platform): string {
  return platform === "windows" ? "cmd /C" : "sh -c";
}

/** A variable as the system's shell reads it. */
export function variableText(variable: string, platform: Platform): string {
  return platform === "windows" ? `%${variable}%` : `"$${variable}"`;
}

/** What `NIMBLE_FOCUSED_BUNDLE_ID` holds on each system. */
export function appIdMeaning(platform: Platform): string {
  return { macos: "the bundle ID", windows: "the executable or AUMID", linux: "the desktop ID" }[platform];
}

export const COMMAND_EXAMPLE: Record<Platform, string> = {
  macos: "shortcuts run \"Focus: Mail\"",
  windows: "start ms-settings:quiethours",
  linux: "notify-send \"Time to focus\"",
};

export const EVENT_EXAMPLE: Record<Platform, { use: string; workspace: string; focus: string }> = {
  macos: {
    use: "write the Workspace to a file your status bar reads",
    workspace: "echo \"$NIMBLE_FOCUSED_WORKSPACE\" > /tmp/nimble-workspace",
    focus: "echo \"$NIMBLE_FOCUSED_APP\" > /tmp/nimble-app",
  },
  windows: {
    use: "write the Workspace to a file your status bar reads",
    workspace: "echo %NIMBLE_FOCUSED_WORKSPACE% > %TEMP%\\nimble-workspace.txt",
    focus: "echo %NIMBLE_FOCUSED_APP% > %TEMP%\\nimble-app.txt",
  },
  linux: {
    use: "tell your status bar",
    workspace: "notify-send Nimble \"$NIMBLE_FOCUSED_WORKSPACE\"",
    focus: "echo \"$NIMBLE_FOCUSED_APP\" > /tmp/nimble-app",
  },
};

export function ago(at: number, now: number): string {
  const seconds = Math.max(0, Math.round((now - at) / 1000));
  if (seconds < 60) return `${seconds} s ago`;
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes} min ago`;
  return `${Math.round(minutes / 60)} h ago`;
}
