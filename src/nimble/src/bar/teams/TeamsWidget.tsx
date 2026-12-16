import { memo, type ReactNode } from "react";
import type { TeamsReading } from "./api";
import { TeamsGlyph, TeamsIcon } from "./TeamsIcon";
import { TeamsReadingContext, useTeamsReading, useTeamsSubscription } from "./useTeamsReading";
import { teamsState, teamsSummary } from "./words";
import "./teams.css";

function LiveTeamsReadings({ enabled, children }: { enabled: boolean; children: ReactNode }) {
  return <TeamsReadingContext.Provider value={useTeamsSubscription(enabled)}>{children}</TeamsReadingContext.Provider>;
}

export function TeamsReadings({ enabled = true, value, children }: { enabled?: boolean; value?: TeamsReading; children: ReactNode }) {
  if (value !== undefined) return <TeamsReadingContext.Provider value={value}>{children}</TeamsReadingContext.Provider>;
  return <LiveTeamsReadings enabled={enabled}>{children}</LiveTeamsReadings>;
}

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
