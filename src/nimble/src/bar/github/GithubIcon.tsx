import type { GithubBadge } from "./words";

export const MARK = "M12 2.4a9.6 9.6 0 0 0-3 18.7c.5.1.6-.2.6-.5v-1.7c-2.7.6-3.2-1.2-3.2-1.2-.4-1.1-1.1-1.4-1.1-1.4-.9-.6.1-.6.1-.6 1 .1 1.5 1 1.5 1 .9 1.5 2.3 1.1 2.9.8.1-.6.3-1.1.6-1.3-2.1-.2-4.4-1.1-4.4-4.7 0-1 .4-1.9 1-2.6-.1-.3-.4-1.2.1-2.5 0 0 .8-.3 2.6 1a9 9 0 0 1 4.8 0c1.8-1.3 2.6-1 2.6-1 .5 1.3.2 2.2.1 2.5.6.7 1 1.6 1 2.6 0 3.7-2.3 4.5-4.4 4.7.3.3.7.9.7 1.8v2.7c0 .3.2.6.7.5A9.6 9.6 0 0 0 12 2.4z";

const BADGES: Record<GithubBadge, string> = {
  plus: "M19.5 15.6v5.2M16.9 18.2h5.2",
  terminal: "M16.4 16.2l2.2 2-2.2 2M19.6 20.4h2.4",
  clock: "M19.2 15.8v2.6l1.6 1",
  alert: "M19.2 15.4v3M19.2 20.6h.01",
};

export function GithubMark({ badge, size = 24 }: { badge: GithubBadge | null; size?: number }) {
  return (
    <svg className="bar-github-mark" width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
      <path className="bar-github-cat" d={MARK} />
      {badge && <>
        <circle className="bar-github-badge-disc" cx="19.2" cy="18.2" r="4.6" />
        <path className="bar-github-badge" d={BADGES[badge]} />
      </>}
    </svg>
  );
}

const PATHS = {
  passed: <path d="M8 1.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zm3.1 4.9L7.3 10.2 5 7.9" />,
  failed: <path d="M8 1.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zM5.7 5.7l4.6 4.6m0-4.6-4.6 4.6" />,
  running: <path d="M8 1.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zM8 4.5V8l2.3 1.4" />,
  none: <path d="M4.5 8h7" />,
};

export function CheckIcon({ check }: { check: keyof typeof PATHS }) {
  return <svg className="bar-github-check" data-check={check} viewBox="0 0 16 16" aria-hidden="true">{PATHS[check]}</svg>;
}
