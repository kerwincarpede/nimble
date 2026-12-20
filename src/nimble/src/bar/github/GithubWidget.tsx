import { memo } from "react";
import { githubChannel, useGithubReading, useNow } from "../readings";
import { GithubMark } from "./GithubIcon";
import { badge, building, capsuleLabel, health, markCount, saved } from "./words";
import "./github.css";

export const GithubReadings = githubChannel.Readings;

export const GithubWidget = memo(function GithubWidget({ glyph = false, expanded, onOpen, now: given }: {
  glyph?: boolean;
  expanded: boolean;
  onOpen: (trigger: HTMLButtonElement, pointer?: boolean) => void;
  now?: number;
}) {
  const reading = useGithubReading();
  const now = useNow(given);
  if (!reading) return null;
  const count = markCount(reading);
  const motion = reading.status === "ready" && building(reading) && !saved(reading, now) ? reading.buildAnimation ?? "orbit" : "off";
  const tone = reading.status === "ready" ? health(reading) : null;
  const label = capsuleLabel(reading, now);
  return (
    <button type="button" className="bar-slot bar-device-widget bar-github" aria-label={label}
      data-glyph={glyph || undefined} data-tone={tone ?? undefined} data-saved={saved(reading, now) || undefined}
      data-building={motion === "off" ? undefined : motion}
      aria-haspopup="dialog" aria-expanded={expanded} data-panel-trigger onClick={(event) => onOpen(event.currentTarget, event.detail > 0)}>
      <GithubMark badge={badge(reading, now)} building={motion} />
      {count !== null && <span className="bar-github-count" aria-hidden="true">{count}</span>}
    </button>
  );
});
