import { invoke } from "@tauri-apps/api/core";

export type AiTone = "ok" | "warn" | "bad";

export interface AiSummary {
  percent: number | null;
  tone: AiTone;
  stale: boolean;
  ageMinutes: number | null;
  provider: string | null;
  limit: string | null;
  balances: AiBalance[];
}

export interface AiBalance {
  id: string;
  provider?: string;
  name: string;
  percent: number | null;
  tone: AiTone;
  stale: boolean;
  ageMinutes: number | null;
  limit: string | null;
}

export type AiDisplay = "lowest" | "byProvider" | "numbers";

export type AiProviderId = "claude" | "codex" | "copilot" | "antigravity";

/** One tracked account. Older settings listed provider ids instead. */
export interface AiAccount {
  id: string;
  provider: AiProviderId;
  name?: string;
  nickname?: string;
  paused?: boolean;
  profile?: string;
  identity?: string;
}

/** A Codex profile that finished signing in, or one the user chose. */
export interface AiConnected {
  profile: string;
  identity: string | null;
  name: string | null;
}

export interface AiLimit {
  name: string;
  group: string | null;
  remaining: number;
  tone: AiTone;
  resetsAt: number | null;
  resetsInMinutes: number | null;
  pace: number | null;
  behind: number | null;
}

export interface AiWarning {
  limit: string;
  behind: number;
  runsOutAt: number | null;
}

export interface AiProvider {
  id: string;
  provider?: string;
  name: string;
  detail: string | null;
  status: "fresh" | "stale" | "none";
  ageMinutes: number | null;
  message: string | null;
  limits: AiLimit[];
  warning: AiWarning | null;
  resets?: number | null;
  retryAt?: number | null;
  signIn?: boolean;
}

export interface AiRefresh {
  configured: boolean;
  running: boolean;
}

export interface AiUsage {
  revision: number;
  summary: AiSummary;
  providers: AiProvider[] | null;
  refresh: AiRefresh;
  display: AiDisplay;
}

export function aiUsageEvent(label: string): string {
  return `bar://ai-usage/${label}`;
}

export function aiUsage(): Promise<AiUsage> {
  return invoke("ai_usage");
}

export function aiUsageRefresh(): Promise<void> {
  return invoke("ai_usage_refresh");
}

export function aiUsageSignIn(account: string): Promise<AiConnected> {
  return invoke("ai_usage_sign_in", { account });
}

export function aiUsageSignInCancel(account: string): Promise<void> {
  return invoke("ai_usage_sign_in_cancel", { account });
}

export function aiUsageProfile(profile: string): Promise<AiConnected> {
  return invoke("ai_usage_profile", { profile });
}

export function aiUsageReconnected(account: string): Promise<void> {
  return invoke("ai_usage_reconnected", { account });
}
