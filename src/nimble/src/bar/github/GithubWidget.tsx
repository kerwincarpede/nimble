import { memo, type ReactNode } from "react";
import type { GithubReading } from "./api";
import { GithubMark } from "./GithubIcon";
import { GithubReadingContext, useGithubReading, useGithubSubscription, useNow } from "./useGithubReading";
import { badge, capsuleLabel, health, needsYou, saved } from "./words";
import "./github.css";

function LiveGithubReadings({ enabled, children }: { enabled: boolean; children: ReactNode }) {
  return <GithubReadingContext.Provider value={useGithubSubscription(enabled)}>{children}</GithubReadingContext.Provider>;
}

export function GithubReadings({ enabled = true, value, children }: { enabled?: boolean; value?: GithubReading; children: ReactNode }) {
  if (value !== undefined) return <GithubReadingContext.Provider value={value}>{children}</GithubReadingContext.Provider>;
  return <LiveGithubReadings enabled={enabled}>{children}</LiveGithubReadings>;
}

export const GithubWidget = memo(function GithubWidget({ glyph = false, expanded, onOpen, now: given }: {
  glyph?: boolean;
  expanded: boolean;
  onOpen: (trigger: HTMLButtonElement) => void;
  now?: number;
}) {
  const reading = useGithubReading();
  const now = useNow(given);
  if (!reading) return null;
  const { count, partial } = needsYou(reading);
  const shown = reading.status === "ready" && !partial && count > 0;
  const tone = reading.status === "ready" ? health(reading) : null;
  const label = capsuleLabel(reading, now);
  return (
    <button type="button" className="bar-slot bar-device-widget bar-github" aria-label={label}
      data-glyph={glyph || undefined} data-tone={tone ?? undefined} data-saved={saved(reading, now) || undefined}
      aria-haspopup="dialog" aria-expanded={expanded} data-panel-trigger onClick={(event) => onOpen(event.currentTarget)}>
      <GithubMark badge={badge(reading, now)} />
      {shown && <span className="bar-github-count" aria-hidden="true">{count}</span>}
    </button>
  );
});
