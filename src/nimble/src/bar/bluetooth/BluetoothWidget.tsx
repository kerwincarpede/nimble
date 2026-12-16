import { memo, type ReactNode } from "react";
import type { BluetoothReading } from "./api";
import { BluetoothGlyph, BluetoothIcon } from "./BluetoothIcon";
import { BluetoothReadingContext, useBluetoothReading, useBluetoothSubscription } from "./useBluetoothReading";
import { bluetoothSummary } from "./words";
import "./bluetooth.css";

function LiveBluetoothReadings({ enabled, children }: { enabled: boolean; children: ReactNode }) {
  return <BluetoothReadingContext.Provider value={useBluetoothSubscription(enabled)}>{children}</BluetoothReadingContext.Provider>;
}

export function BluetoothReadings({ enabled = true, value, children }: { enabled?: boolean; value?: BluetoothReading; children: ReactNode }) {
  if (value !== undefined) return <BluetoothReadingContext.Provider value={value}>{children}</BluetoothReadingContext.Provider>;
  return <LiveBluetoothReadings enabled={enabled}>{children}</LiveBluetoothReadings>;
}

export const BluetoothWidget = memo(function BluetoothWidget({ glyph = false, expanded, onOpen }: {
  glyph?: boolean;
  expanded: boolean;
  onOpen: (trigger: HTMLButtonElement) => void;
}) {
  const bluetooth = useBluetoothReading()?.bluetooth;
  if (!bluetooth) return null;
  const { state } = bluetooth;
  const title = bluetoothSummary(bluetooth);
  return (
    <button type="button" className="bar-slot bar-device-widget bar-bluetooth" aria-label={title} title={title}
      data-glyph={glyph || undefined} data-state={state}
      aria-haspopup="dialog" aria-expanded={expanded} data-panel-trigger onClick={(event) => onOpen(event.currentTarget)}>
      {glyph ? <BluetoothGlyph state={state} /> : <BluetoothIcon state={state} />}
    </button>
  );
});
