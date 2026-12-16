import { createContext } from "react";
import { useBarReading } from "../useBarReading";
import { systemReading, systemReadingEvent, type SystemReading } from "./api";

export const SystemPanelReading = createContext<SystemReading | null>(null);

const SOURCE = { event: systemReadingEvent, read: systemReading };

export function useSystemReading(enabled = true) {
  return useBarReading(SOURCE, enabled);
}
