import type { SegmentOption } from "../app/controls";
import type { AiAccount, AiDisplay, AiProviderId } from "./ai-usage/api";

export const AI_PROVIDERS: { id: AiProviderId; name: string; login: string }[] = [
  { id: "claude", name: "Claude", login: "Claude Code" },
  { id: "codex", name: "Codex", login: "Codex CLI" },
  { id: "copilot", name: "GitHub Copilot", login: "GitHub CLI" },
  { id: "antigravity", name: "Antigravity", login: "Antigravity CLI" },
];
export const AI_INTERVALS = [1, 2, 5, 10, 15, 30];
export const AI_DISPLAYS: SegmentOption<AiDisplay>[] = [
  { value: "lowest", label: "Lowest balance" },
  { value: "byProvider", label: "Rings" },
  { value: "numbers", label: "Numbers" },
];

export type AiUsageSettings = { accounts: AiAccount[]; intervalMinutes: number; display: AiDisplay };

export const providerOf = (id: AiProviderId) => AI_PROVIDERS.find((provider) => provider.id === id)!;
const isProvider = (value: unknown): value is AiProviderId => AI_PROVIDERS.some(({ id }) => id === value);

/** Reads saved settings, turning older provider selections into accounts keyed by provider id. */
export function aiUsageSettings(value: unknown): AiUsageSettings {
  const stored = value && typeof value === "object" ? value as Record<string, unknown> : {};
  const accounts: AiAccount[] = [];
  const add = (account: AiAccount) => {
    if (account.id && !accounts.some(({ id }) => id === account.id)) accounts.push(account);
  };
  for (const entry of Array.isArray(stored.accounts) ? stored.accounts : []) {
    if (entry && typeof entry === "object" && typeof entry.id === "string" && isProvider(entry.provider)) add(entry as AiAccount);
  }
  for (const id of Array.isArray(stored.providers) ? stored.providers : []) {
    if (isProvider(id)) add({ id, provider: id });
  }
  const interval = stored.intervalMinutes;
  return {
    accounts,
    intervalMinutes: typeof interval === "number" && AI_INTERVALS.includes(interval) ? interval : 5,
    display: stored.display === "lowest" || stored.display === "numbers" ? stored.display : "byProvider",
  };
}

export function accountName(account: AiAccount): string {
  return account.nickname?.trim() || account.name?.trim() || providerOf(account.provider).name;
}

/** A name no other account uses, so two accounts never read the same. */
export function distinctName(base: string, accounts: AiAccount[]): string {
  const taken = new Set(accounts.map(accountName));
  if (!taken.has(base)) return base;
  let count = 2;
  while (taken.has(`${base} ${count}`)) count += 1;
  return `${base} ${count}`;
}

/**
 * An id no account has used. Codex ids name the account's profile folder, so a
 * new one never reuses a removed account's id and its kept sign-in.
 */
export function newId(provider: AiProviderId, accounts: AiAccount[], unique: () => string = randomSuffix): string {
  if (provider !== "codex" && !accounts.some(({ id }) => id === provider)) return provider;
  let id = `${provider}-${unique()}`;
  while (accounts.some((account) => account.id === id)) id = `${provider}-${unique()}`;
  return id;
}

function randomSuffix(): string {
  return `${Date.now().toString(36)}${Math.floor(Math.random() * 36 ** 4).toString(36).padStart(4, "0")}`;
}
