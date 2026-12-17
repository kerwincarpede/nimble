import { createContext, useContext, useEffect, useState } from "react";
import { aiUsage, aiUsageEvent, type AiUsage } from "./ai-usage/api";
import { bluetoothReading, bluetoothReadingEvent } from "./bluetooth/api";
import { githubReading, githubReadingEvent } from "./github/api";
import { networkReading, networkReadingEvent, type NetworkConnection, type NetworkReading } from "./network/api";
import { systemReading, systemReadingEvent, type SystemReading } from "./system/api";
import { teamsReading, teamsReadingEvent } from "./teams/api";
import { barReadings, type ReadingSource } from "./useBarReading";

export const SYSTEM_SOURCE: ReadingSource<SystemReading> = { event: systemReadingEvent, read: systemReading };
export const SystemPanelReading = createContext<SystemReading | null>(null);

export const AI_USAGE_SOURCE: ReadingSource<AiUsage> = {
  event: aiUsageEvent,
  read: aiUsage,
  again: false,
  acceptEqual: true,
  merge: (current, next) => next.providers === null && current.providers ? { ...next, providers: current.providers } : next,
};
export const AiUsagePanelContext = createContext<AiUsage | null>(null);

export const NETWORK_SOURCE: ReadingSource<NetworkReading> = { event: networkReadingEvent, read: networkReading };
export const NetworkReadingContext = createContext<NetworkReading | null>(null);
export const NetworkConnectionContext = createContext<NetworkConnection | null>(null);
export const useNetworkReading = () => useContext(NetworkReadingContext);

export const bluetoothChannel = barReadings({ event: bluetoothReadingEvent, read: bluetoothReading });
export const useBluetoothReading = bluetoothChannel.useReading;

export const teamsChannel = barReadings({ event: teamsReadingEvent, read: teamsReading });
export const useTeamsReading = teamsChannel.useReading;

export const githubChannel = barReadings({ event: githubReadingEvent, read: githubReading });
export const useGithubReading = githubChannel.useReading;

export function useNow(given?: number): number {
  const [now, setNow] = useState(() => given ?? Date.now() / 1000);
  useEffect(() => {
    if (given !== undefined) return;
    const timer = window.setInterval(() => setNow(Date.now() / 1000), 30_000);
    return () => window.clearInterval(timer);
  }, [given]);
  return given ?? now;
}
