import type { GithubBuildAnimation } from "./api";
import { Octicon, type OcticonName } from "./Octicon";
import type { GithubBadge } from "./words";

const BADGE_ICON: Record<GithubBadge, OcticonName> = { plus: "plus", terminal: "terminal", clock: "clock", alert: "alert" };

/** The mark, its badge, and the extra layer a running build's animation draws. */
export function GithubMark({ badge, building = "off" }: { badge: GithubBadge | null; building?: GithubBuildAnimation }) {
  return (
    <span className="bar-github-symbol">
      <Octicon name="mark-github" size={19} className="bar-github-mark" />
      {building === "sheen" && <Octicon name="mark-github" size={19} className="bar-github-sheen" />}
      {building === "orbit" && <i className="bar-github-orbit" />}
      {badge
        ? <i className="bar-github-badge" data-badge={badge}><Octicon name={BADGE_ICON[badge]} size={11} /></i>
        : building === "spinner" && <i className="bar-github-badge bar-github-spinner"><b /></i>}
    </span>
  );
}
