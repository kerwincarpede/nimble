import { useEffect, useSyncExternalStore } from "react";
import { useHost } from "../app/platform";
import { useWorkspaces } from "../workspace/useWorkspaces";
import { saveSetting, setting, subscribeSettings } from "../runtime/settingStore";
import { useChoiceOpen } from "./choosing";
import { wantsSnippet } from "./navigation";
import { leadersProblem } from "./triggers";
import { useLeaders } from "./useLeaders";

export const AUTOSAVE_DELAY_MS = 600;

function autosaveOn(): boolean {
  return setting("autosave") !== false;
}

function setAutosave(on: boolean): Promise<void> {
  return saveSetting("autosave", on);
}

export function useAutosave(): [boolean, (on: boolean) => Promise<void>] {
  return [useSyncExternalStore(subscribeSettings, autosaveOn), setAutosave];
}

let statuses = 0;
const statusListeners = new Set<() => void>();

function subscribeStatus(listener: () => void) {
  statusListeners.add(listener);
  return () => statusListeners.delete(listener);
}

function countStatus(change: number) {
  statuses += change;
  for (const listener of statusListeners) listener();
}

export function useShowsStatus() {
  useEffect(() => {
    countStatus(1);
    return () => countStatus(-1);
  }, []);
}

export function useStatusShown(): boolean {
  return useSyncExternalStore(subscribeStatus, () => statuses > 0);
}

export interface SaveBlock {
  problem: string | null;
  reason: string | null;
  choosing: boolean;
}

export function useSaveBlock(): SaveBlock {
  const { platform } = useHost();
  const { profiles } = useWorkspaces();
  const { config, saved, changedOutside, error } = useLeaders();
  const choiceOpen = useChoiceOpen();
  const problem = config ? leadersProblem(config.leaders, platform, profiles, saved?.leaders) : null;
  const reason = changedOutside
    ? "The configuration changed outside Nimble. Reload to get the latest, then make your changes again."
    : error ?? problem;
  return { problem, reason, choosing: choiceOpen && reason === problem && wantsSnippet(problem) };
}
