import { createContext, useContext } from "react";
import { useBarReading } from "../useBarReading";
import { bluetoothReading, bluetoothReadingEvent, type BluetoothReading } from "./api";

export const BluetoothReadingContext = createContext<BluetoothReading | null>(null);

const SOURCE = { event: bluetoothReadingEvent, read: bluetoothReading };

export function useBluetoothSubscription(enabled: boolean) {
  return useBarReading(SOURCE, enabled);
}

export function useBluetoothReading() {
  return useContext(BluetoothReadingContext);
}
