import { createContext, useContext, useSyncExternalStore } from "react";
import { useReadingSubscription } from "../useBarReading";
import type { DeviceReadings } from "./deviceReadings";
import { deviceReading, deviceReadingEvent } from "./api";

const DEVICE_SOURCE = { event: deviceReadingEvent, read: deviceReading, again: false };

export const DeviceReadingsContext = createContext<DeviceReadings | null>(null);

export function useDeviceReadings() {
  const readings = useContext(DeviceReadingsContext);
  if (!readings) throw new Error("The Device controls need the bar's device readings.");
  return readings;
}

export function useDeviceReading() {
  const readings = useDeviceReadings();
  return useSyncExternalStore(readings.subscribe, readings.current);
}

export function useDeviceSubscription(readings: DeviceReadings, enabled = true) {
  useReadingSubscription(DEVICE_SOURCE, enabled, readings.observe);
}
