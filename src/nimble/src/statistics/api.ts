import { invoke } from "@tauri-apps/api/core";

export interface StatisticsStatus {
  confirmed: boolean;
  share: boolean;
  doNotTrack: boolean;
  sends: boolean;
}

export type StatisticsRoute = "quick" | "custom";

export function statistics(): Promise<StatisticsStatus> {
  return invoke<StatisticsStatus>("statistics");
}

export function statisticsPreview(route: StatisticsRoute | null): Promise<string> {
  return invoke<string>("statistics_preview", { route });
}

export function setShareStatistics(share: boolean): Promise<void> {
  return invoke<void>("set_share_statistics", { share });
}

export function confirmStatistics(route: StatisticsRoute | null): Promise<void> {
  return invoke<void>("confirm_statistics", { route });
}
