import { memo } from "react";
import { teamsChannel, useTeamsReading } from "../readings";
import { TeamsGlyph, TeamsIcon } from "./TeamsIcon";
import { teamsState, teamsSummary } from "./words";
import "./teams.css";

export const TeamsReadings = teamsChannel.Readings;

export const TeamsWidget = memo(function TeamsWidget({ glyph = false, expanded, onOpen }: {
  glyph?: boolean;
  expanded: boolean;
  onOpen: (trigger: HTMLButtonElement) => void;
}) {
  const status = useTeamsReading()?.status;
  if (!status) return null;
  const title = teamsSummary(status);
  return (
    <button type="button" className="bar-slot bar-device-widget bar-teams" aria-label={title} title={title}
      data-glyph={glyph || undefined} data-state={teamsState(status)}
      aria-haspopup="dialog" aria-expanded={expanded} data-panel-trigger onClick={(event) => onOpen(event.currentTarget)}>
      {glyph ? <TeamsGlyph status={status} /> : <TeamsIcon status={status} />}
    </button>
  );
});
