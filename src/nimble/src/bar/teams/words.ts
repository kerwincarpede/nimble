import type { TeamsStatus } from "./api";

export type TeamsState = "off" | "running" | "call";

const STATE_NAME: Record<TeamsState, string> = { off: "Not running", running: "Running", call: "In a call" };

export function teamsState({ running, inCall }: TeamsStatus): TeamsState {
  return !running ? "off" : inCall ? "call" : "running";
}

export function stateName(status: TeamsStatus): string {
  return STATE_NAME[teamsState(status)];
}

export function teamsSummary(status: TeamsStatus): string {
  const { unread } = status;
  return [
    `Teams: ${stateName(status)}`,
    unread?.any && (unread.count === null ? "unread items" : `${unread.count} unread`),
  ].filter(Boolean).join(", ");
}
