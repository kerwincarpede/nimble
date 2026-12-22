export type StepId = "windows" | "style" | "workspaces" | "apps" | "statistics" | "done";
export type Route = "welcome" | "quick" | "custom";

export const STEP_LABELS: Record<StepId, string> = {
  windows: "Windows", style: "Key style", workspaces: "Workspaces", apps: "Leader and apps", statistics: "Statistics", done: "Done",
};

export const SKIP_NOTES: Record<Exclude<StepId, "statistics" | "done">, string> = {
  windows: "Skipping leaves your windows as they are.",
  style: "Skipping leaves window keys unset.",
  workspaces: "Skipping makes 4 numbered Workspaces.",
  apps: "Skipping leaves the leader and app keys unset.",
};

export function setupSteps(limited: boolean, tile: boolean | null): StepId[] {
  if (limited) return ["apps", "statistics", "done"];
  return ["windows", "style", ...(tile ? ["workspaces" as const] : []), "apps", "statistics", "done"];
}
