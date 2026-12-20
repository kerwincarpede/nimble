import { useSyncExternalStore } from "react";
import type { BarSettingsStatus } from "../../bar/api";
import { aiUsageSettings } from "../../bar/aiAccounts";
import { githubSettings } from "../../bar/githubSettings";
import { setting, subscribeSettings } from "../../runtime/settingStore";

export interface WidgetsSetUp {
  accounts: number;
  repositories: number;
}

/** How many AI usage accounts and GitHub repositories the user added; both apply to every display. */
export function useWidgetsSetUp(): WidgetsSetUp {
  const ai = useSyncExternalStore(subscribeSettings, () => setting("aiUsage"));
  const github = useSyncExternalStore(subscribeSettings, () => setting("github"));
  return { accounts: aiUsageSettings(ai).accounts.length, repositories: githubSettings(github).repositories.length };
}

export function shownOn(status: BarSettingsStatus, id?: string): number {
  const display = status.displays.find((entry) => entry.id === id) ?? status.displays.find((entry) => entry.main) ?? status.displays[0];
  return display ? display.whatShows.filter((row) => row.enabled && status.capsules.includes(row.id)).length : 0;
}

/** The Widgets entry's summary, such as "9 shown · GitHub set up". */
export function widgetsText(status: BarSettingsStatus | null, { accounts, repositories }: WidgetsSetUp): string {
  if (!status) return "";
  const setUp = [accounts > 0 && status.capsules.includes("ai") && "AI usage", repositories > 0 && status.capsules.includes("github") && "GitHub"].filter(Boolean).join(" and ");
  return [`${shownOn(status)} shown`, setUp && `${setUp} set up`].filter(Boolean).join(" · ");
}
