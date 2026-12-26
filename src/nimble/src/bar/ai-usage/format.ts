import { ENGLISH_DATES } from "../../app/format";
import type { Platform } from "../../runtime/types";
import type { AiBalance, AiLimit, AiProvider, AiSummary, AiWarning } from "./api";

export function ageText(minutes: number): string {
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  if (hours < 48) return `${hours} h`;
  return `${Math.floor(hours / 24)} d`;
}

function staleText({ stale, ageMinutes }: { stale: boolean; ageMinutes: number | null }): string {
  if (!stale) return "";
  return ageMinutes !== null && ageMinutes >= 1 ? `, ${ageText(ageMinutes)} old` : ", stale";
}

export function checkedText(minutes: number | null): string {
  if (minutes === null) return "Checked at an unknown time";
  return minutes < 1 ? "Checked just now" : `Checked ${ageText(minutes)} ago`;
}

export function resetsInText(minutes: number | null): string | null {
  if (minutes === null) return null;
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) {
    const rest = minutes % 60;
    return rest ? `${hours} h ${rest} min` : `${hours} h`;
  }
  const days = Math.floor(hours / 24);
  const extra = hours % 24;
  return extra ? `${days} d ${extra} h` : `${days} d`;
}

export function resetsText(minutes: number | null): string | null {
  const left = resetsInText(minutes);
  return left === null ? null : left === "now" ? "Resets now" : `Resets in ${left}`;
}

export function limitName(name: string, group: string | null): { main: string; window: string | null; group: string | null } {
  const hours = /^(\d+)-hour$/.exec(name);
  return hours ? { main: "Session", window: `${hours[1]} h`, group } : { main: name, window: null, group };
}

const ORDER = ["claude", "codex", "copilot", "antigravity"];
export function providerRank(id: string): number {
  const index = ORDER.indexOf(id);
  return index < 0 ? ORDER.length : index;
}

const sameDay = (a: Date, b: Date) => a.toDateString() === b.toDateString();

export function runsOutText(at: number, now: Date = new Date()): string {
  const when = new Date(at * 1000);
  if (sameDay(when, now)) {
    return `at ${when.toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" })}`;
  }
  return `on ${when.toLocaleDateString(ENGLISH_DATES, { weekday: "long" })}`;
}

export function nextCheckText(at: number): string {
  return `Next check at ${new Date(at * 1000).toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" })}.`;
}

export function warningText(warning: AiWarning, now: Date = new Date()): string {
  const head = `${warning.limit} is ${warning.behind}% behind pace.`;
  return warning.runsOutAt === null ? head : `${head} At this rate it runs out ${runsOutText(warning.runsOutAt, now)}.`;
}

export function signInPlace(platform: Platform): string {
  return {
    macos: "",
    windows: " Nimble uses your sign-ins on Windows, not in WSL.",
    linux: " Nimble uses your sign-ins on this computer.",
  }[platform];
}

export function summaryText(summary: AiSummary): string {
  if (summary.percent === null) return "AI usage: no reading";
  const what = [summary.provider, summary.limit].filter(Boolean).join(" ");
  const age = staleText(summary);
  return `AI usage: ${summary.percent}% left${what ? ` (${what})` : ""}${age}`;
}

export function balanceText(balance: AiBalance): string {
  if (balance.percent === null) return `${balance.name}: no reading`;
  const age = staleText(balance);
  return `${balance.name}: ${balance.percent}% left${balance.limit ? ` (${balance.limit})` : ""}${age}`;
}

/** A clock time such as "11:20" for a Unix time in seconds. */
export function clockText(at: number): string {
  return new Date(at * 1000).toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" });
}

export function resetAtText(at: number, now: Date = new Date()): string {
  const when = new Date(at * 1000);
  if (sameDay(when, now)) return clockText(at);
  const soon = at * 1000 - now.getTime() < 6 * 24 * 3_600_000;
  const day = when.toLocaleDateString(ENGLISH_DATES, soon ? { weekday: "short" } : { day: "numeric", month: "short" });
  return soon ? `${day} ${clockText(at)}` : day;
}

/** The compact reset used in the bar, such as "2h 10m", "42m" or "3d 4h". */
export function shortResetText(minutes: number | null): string | null {
  const long = resetsInText(minutes);
  return long === null ? null : long.replace(/ (h|d|min)\b/g, (_, unit: string) => unit === "min" ? "m" : unit);
}

/** A limit's short name, such as "5 h" for a 5-hour session. */
export function shortLimitName(name: string): string {
  const hours = /^(\d+)-hour$/.exec(name);
  return hours ? `${hours[1]} h` : name;
}

/** The two lines of the behind-pace note: "12% behind pace" and when it runs out. */
export function paceNote(warning: AiWarning, resetsAt: number | null, now: Date = new Date()): { head: string; detail: string | null } {
  const head = `${warning.behind}% behind pace`;
  if (warning.runsOutAt === null) return { head, detail: null };
  const out = runsOutText(warning.runsOutAt, now);
  if (resetsAt === null || resetsAt <= warning.runsOutAt) return { head, detail: `Runs out ${out}.` };
  const early = Math.round((resetsAt - warning.runsOutAt) / 60);
  const reset = sameDay(new Date(resetsAt * 1000), now) ? `the ${clockText(resetsAt)} reset` : "the reset";
  return { head, detail: `Runs out ${out}, ${resetsInText(early)} before ${reset}.` };
}

const isSession = (name: string) => name === "Session" || /^\d+-hour$/.test(name);

/**
 * The limit a reading shows, by the same rule as the backend's shown_limit:
 * one that has reached 0, else the lowest session limit, else the lowest.
 */
export function shownLimit(provider: AiProvider): AiLimit | null {
  const lowest = (limits: AiLimit[]) => limits.reduce<AiLimit | null>((low, limit) => low === null || limit.remaining < low.remaining ? limit : low, null);
  return provider.limits.find((limit) => limit.remaining === 0)
    ?? lowest(provider.limits.filter((limit) => isSession(limit.name)))
    ?? lowest(provider.limits);
}

export const qualifiedName = (limit: AiLimit) => limit.group ? `${limit.group} · ${limit.name}` : limit.name;

/** A limit's own pace: behind only when that limit is, and its run-out only when the warning is for it. */
export function limitPace({ warning }: AiProvider, limit: AiLimit): { behind: number | null; runsOutAt: number | null } {
  const runsOutAt = warning && limit.behind && warning.limit === qualifiedName(limit) ? warning.runsOutAt : null;
  return { behind: limit.behind && limit.behind > 0 ? limit.behind : null, runsOutAt };
}

/** The pace of the limit a reading shows. */
export function shownPace(provider: AiProvider): { limit: AiLimit; behind: number | null; runsOutAt: number | null } | null {
  const limit = shownLimit(provider);
  return limit && { limit, ...limitPace(provider, limit) };
}

export type AccountState = "live" | "stale" | "waiting" | "signin" | "error" | "none";

/** How an account's reading stands: a 429 wait, a lost sign-in and an error each read apart from plain stale. */
export function accountState(provider: AiProvider | undefined, percent: number | null, stale: boolean): AccountState {
  if (provider?.retryAt) return "waiting";
  if (provider?.signIn) return "signin";
  if (percent === null) return provider?.message ? "error" : "none";
  if (provider?.status === "stale" && provider.message) return "error";
  return stale ? "stale" : "live";
}

/** The provider's short name for the bar, such as "Codex" for "Codex · Work". */
export const shortAccountName = (name: string) => name.split(" · ")[0];

export interface Closest { provider: AiProvider; limit: AiLimit }

/** The limit with the least left across every account. When limits tie, the one the bar shows wins. */
export function closestLimit(providers: AiProvider[] | null | undefined): Closest | null {
  let best: Closest | null = null;
  for (const provider of providers ?? []) {
    const shown = shownLimit(provider);
    for (const limit of shown ? [shown, ...provider.limits] : []) {
      if (best === null || limit.remaining < best.limit.remaining) best = { provider, limit };
    }
  }
  return best;
}
