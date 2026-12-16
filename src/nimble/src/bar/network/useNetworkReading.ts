import { createContext, useContext } from "react";
import { useBarReading } from "../useBarReading";
import { networkReading, networkReadingEvent, type NetworkReading } from "./api";

export const NetworkReadingContext = createContext<NetworkReading | null>(null);

const SOURCE = { event: networkReadingEvent, read: networkReading };

export function useNetworkSubscription(enabled: boolean) {
  return useBarReading(SOURCE, enabled);
}

export function useNetworkReading() {
  return useContext(NetworkReadingContext);
}
