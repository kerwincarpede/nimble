import type { GithubCard, GithubCheck, GithubEntry, GithubReading } from "./api";

export type GithubBadge = "plus" | "terminal" | "clock" | "alert";
export type GithubTone = "failed" | "running" | null;

export const CHECK_NAME: Record<GithubCheck | "none", string> = {
  passed: "Passed", running: "Running", failed: "Failed", none: "No checks",
};

export function checkName(check: GithubCheck | null): string {
  return CHECK_NAME[check ?? "none"];
}

export function cards(reading: GithubReading | null): GithubCard[] {
  return (reading?.repositories ?? []).flatMap(({ card }) => card ? [card] : []);
}

export function unavailable(reading: GithubReading | null): GithubEntry[] {
  return reading?.status === "ready" ? (reading.repositories ?? []).filter(({ card }) => !card) : [];
}

export function headCheck(card: GithubCard): GithubCheck | null {
  return card.commits.length ? card.commits[card.commits.length - 1].check : null;
}

export function health(reading: GithubReading | null): GithubTone {
  const heads = cards(reading).map(headCheck);
  return heads.includes("failed") ? "failed" : heads.includes("running") ? "running" : null;
}

/** Whether a workflow run is queued or running on any watched default branch. */
export function building(reading: GithubReading | null): boolean {
  return cards(reading).some((card) => Boolean(card.building));
}

/** Open pull requests across every loaded repository, drafts included. */
export function openPullRequests(reading: GithubReading | null): number {
  return cards(reading).reduce((total, card) => total + card.pullRequests, 0);
}

/** The number next to the mark, or null when there is nothing worth counting. */
export function markCount(reading: GithubReading | null): number | null {
  if (reading?.status !== "ready") return null;
  if (reading.count === "pullRequests") return openPullRequests(reading) || null;
  const { count, partial } = needsYou(reading);
  return !partial && count > 0 ? count : null;
}

export function failingYours(card: GithubCard) {
  return card.yours.filter((pr) => pr.check === "failed");
}

export function needsYou(reading: GithubReading | null): { count: number; partial: boolean } {
  const seen = new Set<string>();
  let partial = false;
  for (const card of cards(reading)) {
    partial ||= card.partial;
    for (const pr of [...card.reviews, ...failingYours(card)]) seen.add(`${card.name}#${pr.number}`);
  }
  return { count: seen.size, partial };
}

/** Whether any check has loaded repositories, so the build and count mean something. */
export function known(reading: GithubReading | null): boolean {
  return reading?.status === "ready" && (reading.repositories ?? []).length > 0;
}

export function waiting(reading: GithubReading | null, now: number): boolean {
  return (reading?.retryAt ?? 0) > now;
}

export function saved(reading: GithubReading | null, now: number): boolean {
  return Boolean(reading?.stale) || waiting(reading, now);
}

export function badge(reading: GithubReading | null, now: number): GithubBadge | null {
  const status = reading?.status ?? "empty";
  if (status === "empty") return "plus";
  if (status === "missing" || status === "signedOut") return "terminal";
  if (saved(reading, now)) return "clock";
  if (unavailable(reading).length || needsYou(reading).partial) return "alert";
  return null;
}

export function span(seconds: number): string {
  const minutes = Math.max(0, Math.round(seconds / 60));
  if (minutes < 60) return `${Math.max(1, minutes)} min`;
  const hours = Math.round(minutes / 60);
  if (hours < 48) return `${hours} h`;
  return `${Math.round(hours / 24)} d`;
}

export function checkedText(checkedAt: number | null | undefined, now: number): string {
  if (!checkedAt) return "Not checked yet";
  const minutes = Math.floor((now - checkedAt) / 60);
  return minutes < 1 ? "Checked just now" : `Checked ${span(now - checkedAt)} ago`;
}

export function brokenText(card: GithubCard, now: number): string {
  if (card.brokenSince === null) return "Build failed";
  return `Broken for ${card.brokenAtLeast ? "at least " : ""}${span(now - card.brokenSince)}`;
}

export function plural(count: number, one: string, many = `${one}s`): string {
  return `${count} ${count === 1 ? one : many}`;
}

export function capsuleLabel(reading: GithubReading | null, now: number): string {
  const status = reading?.status ?? "empty";
  if (status === "empty") return "GitHub: No repositories yet";
  if (status === "missing") return "GitHub: Install GitHub CLI";
  if (status === "signedOut") return "GitHub: Sign in to GitHub";
  if (!known(reading)) {
    if (waiting(reading, now)) return "GitHub: Rate limit · GitHub paused checks";
    if (reading?.stale) return "GitHub: Out of date · Couldn’t reach GitHub";
    return "GitHub: Checking…";
  }
  const tone = health(reading);
  const build = tone === "failed" ? (building(reading) ? "Broken build · Building" : "Broken build")
    : tone === "running" || building(reading) ? "Building"
      : cards(reading).some((card) => headCheck(card) === "passed") ? "Passing"
        : cards(reading).length ? CHECK_NAME.none
          : reading?.repositories?.length === 1 ? "Repository unavailable" : "Repositories unavailable";
  if (reading?.count === "pullRequests") {
    const open = openPullRequests(reading);
    return `GitHub: ${build} · ${open ? plural(open, "open pull request") : "No open pull requests"}`;
  }
  const { count, partial } = needsYou(reading);
  const need = partial ? "Some pull requests are missing" : count ? `${saved(reading, now) ? "Last count" : "Needs you"} · ${count}` : "Nothing needs you";
  return `GitHub: ${build} · ${need}`;
}

export function list(card: GithubCard, kind: "pulls" | "issues", filter = ""): string {
  const type = kind === "pulls" ? "is%3Apr" : "is%3Aissue";
  return `${card.url}/${kind}?q=is%3Aopen+${type}${filter}`;
}
