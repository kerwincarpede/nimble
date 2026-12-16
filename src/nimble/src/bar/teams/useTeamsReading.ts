import { createContext, useContext } from "react";
import { useBarReading } from "../useBarReading";
import { teamsReading, teamsReadingEvent, type TeamsReading } from "./api";

export const TeamsReadingContext = createContext<TeamsReading | null>(null);

const SOURCE = { event: teamsReadingEvent, read: teamsReading };

export function useTeamsSubscription(enabled: boolean) {
  return useBarReading(SOURCE, enabled);
}

export function useTeamsReading() {
  return useContext(TeamsReadingContext);
}
