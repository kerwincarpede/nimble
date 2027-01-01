import type { SegmentOption } from "../app/controls";
import type { GithubBuildAnimation, GithubCount, GithubProblem } from "./github/api";

export const GITHUB_INTERVALS = [1, 2, 5, 10, 15, 30];
export const GITHUB_COUNTS: SegmentOption<GithubCount>[] = [
  { value: "needsYou", label: "Needs you" },
  { value: "pullRequests", label: "Pull requests" },
];

export const GITHUB_BUILD_ANIMATIONS: { value: GithubBuildAnimation; label: string }[] = [
  { value: "orbit", label: "Orbit ring" },
  { value: "sheen", label: "Sheen" },
  { value: "breathe", label: "Breathe" },
  { value: "spinner", label: "Spinner badge" },
  { value: "off", label: "Off" },
];

export type GithubSettings = { repositories: string[]; intervalMinutes: number; count: GithubCount; buildAnimation: GithubBuildAnimation };

export function githubSettings(value: unknown): GithubSettings {
  const stored = value && typeof value === "object" ? value as Record<string, unknown> : {};
  const repositories = Array.isArray(stored.repositories) ? stored.repositories.filter((name): name is string => typeof name === "string") : [];
  const interval = stored.intervalMinutes;
  return {
    repositories,
    intervalMinutes: typeof interval === "number" && GITHUB_INTERVALS.includes(interval) ? interval : 5,
    count: stored.count === "pullRequests" ? "pullRequests" : "needsYou",
    buildAnimation: GITHUB_BUILD_ANIMATIONS.find(({ value }) => value === stored.buildAnimation)?.value ?? "orbit",
  };
}

export const PROBLEM_TEXT: Record<GithubProblem | "duplicate", string> = {
  format: "Use a name like northwind/lens or a link to a repository on github.com.",
  notFound: "We couldn’t find this repository. Check the spelling and your access.",
  noAccess: "You don’t have access to this repository. Ask its owner for access.",
  duplicate: "You’ve already added this repository.",
  missing: "Install GitHub CLI, then run gh auth login.",
  signedOut: "Run gh auth login to sign in to GitHub.",
  paused: "GitHub paused checks. Try again in 10 to 30 minutes.",
  unavailable: "Couldn’t reach GitHub. Try again.",
};
