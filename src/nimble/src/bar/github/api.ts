import { invoke } from "@tauri-apps/api/core";

export type GithubCheck = "passed" | "running" | "failed";
export type GithubStatus = "empty" | "missing" | "signedOut" | "ready";
export type GithubCount = "needsYou" | "pullRequests";
export type GithubBuildAnimation = "sheen" | "breathe" | "spinner" | "orbit" | "off";
export type GithubProblem = "format" | "notFound" | "noAccess" | "missing" | "signedOut" | "unavailable";

export interface GithubCommit {
  oid: string;
  url: string;
  check: GithubCheck | null;
  /** A workflow run for this commit is queued or running. */
  building?: boolean;
}

export interface GithubFailing {
  name: string | null;
  url: string | null;
}

export interface GithubPullRequest {
  number: number;
  url: string;
  draft: boolean;
  check: GithubCheck | null;
}

export interface GithubCard {
  name: string;
  url: string;
  pushedAt: number | null;
  branch: string | null;
  commits: GithubCommit[];
  /** A workflow run is queued or running on any of the recent commits. */
  building?: boolean;
  brokenSince: number | null;
  brokenAtLeast: boolean;
  failing: GithubFailing | null;
  pullRequests: number;
  drafts: number;
  reviews: GithubPullRequest[];
  yours: GithubPullRequest[];
  partial: boolean;
  issues: number;
  assigned: number | null;
}

export interface GithubEntry {
  name: string;
  card: GithubCard | null;
}

export interface GithubReading {
  revision: number;
  status?: GithubStatus;
  login?: string | null;
  checkedAt?: number | null;
  retryAt?: number | null;
  stale?: boolean;
  checking?: boolean;
  /** The number shown next to the mark: what needs you, or open pull requests. */
  count?: GithubCount;
  /** How the mark moves while a build runs; missing means orbit. */
  buildAnimation?: GithubBuildAnimation;
  repositories?: GithubEntry[];
}

export interface GithubAdded {
  name: string;
  problem: GithubProblem | null;
}

export interface GithubAccount {
  status: GithubStatus;
  login: string | null;
}

export function githubAccount(): Promise<GithubAccount> {
  return invoke("github_account");
}

export function githubReadingEvent(label: string): string {
  return `bar://github-reading/${label}`;
}

export function githubReading(): Promise<GithubReading> {
  return invoke("github_reading");
}

export function githubRefresh(): Promise<void> {
  return invoke("github_refresh");
}

export function githubCheckRepository(repository: string): Promise<GithubAdded> {
  return invoke("github_check_repository", { repository });
}

export function openGithub(url: string): Promise<void> {
  return invoke("open_github", { url });
}
