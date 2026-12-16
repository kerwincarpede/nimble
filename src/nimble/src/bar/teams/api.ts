import { invoke } from "@tauri-apps/api/core";

export interface TeamsUnread {
  any: boolean;
  count: number | null;
}

export interface TeamsStatus {
  running: boolean;
  inCall: boolean | null;
  unread: TeamsUnread | null;
}

export interface TeamsReading {
  revision: number;
  status: TeamsStatus | null;
}

export function teamsReadingEvent(label: string): string {
  return `bar://teams-reading/${label}`;
}

export function teamsReading(): Promise<TeamsReading> {
  return invoke("teams_reading");
}

export function openTeams(): Promise<void> {
  return invoke("open_teams");
}
