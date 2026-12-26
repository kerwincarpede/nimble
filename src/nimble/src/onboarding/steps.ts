export type StepId = "windows" | "style" | "workspaces" | "apps" | "statistics" | "done";
export type Route = "welcome" | "quick" | "custom";

export const STEP_LABELS: Record<StepId, string> = {
  windows: "Windows", style: "Key style", workspaces: "Workspaces", apps: "Leader and apps", statistics: "Statistics", done: "Done",
};

export function skipWorkspacesNote(bar: boolean, coversMenuBar: boolean, existing = 0): string {
  if (existing) {
    if (!bar) return "Skipping keeps your Workspaces.";
    return coversMenuBar ? "Skipping keeps your Workspaces, shows the Workspace bar and hides the menu bar."
      : "Skipping keeps your Workspaces and shows the Workspace bar.";
  }
  if (!bar) return "Skipping makes 4 numbered Workspaces.";
  return coversMenuBar ? "Skipping makes 4 Workspaces, shows the Workspace bar and hides the menu bar."
    : "Skipping makes 4 numbered Workspaces and shows the Workspace bar.";
}

export const SKIP_NOTES: Record<Exclude<StepId, "workspaces" | "statistics" | "done">, string> = {
  windows: "Skipping leaves your windows as they are.",
  style: "Skipping leaves window keys unset.",
  apps: "Skipping leaves the leader and app keys unset.",
};

export function setupSteps(limited: boolean, tile: boolean | null): StepId[] {
  if (limited) return ["apps", "statistics", "done"];
  return ["windows", "style", ...(tile ? ["workspaces" as const] : []), "apps", "statistics", "done"];
}
