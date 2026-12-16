import { Octicon, type OcticonName } from "./Octicon";
import type { GithubBadge } from "./words";

const BADGE_ICON: Record<GithubBadge, OcticonName> = { plus: "plus", terminal: "terminal", clock: "clock", alert: "alert" };

export function GithubMark({ badge }: { badge: GithubBadge | null }) {
  return (
    <span className="bar-github-symbol">
      <Octicon name="mark-github" size={19} className="bar-github-mark" />
      {badge && <i className="bar-github-badge" data-badge={badge}><Octicon name={BADGE_ICON[badge]} size={11} /></i>}
    </span>
  );
}
