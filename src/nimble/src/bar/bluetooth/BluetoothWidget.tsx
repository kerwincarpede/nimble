import { memo } from "react";
import { bluetoothChannel, useBluetoothReading } from "../readings";
import { BluetoothGlyph, BluetoothIcon } from "./BluetoothIcon";
import { bluetoothSummary } from "./words";
import "./bluetooth.css";

export const BluetoothReadings = bluetoothChannel.Readings;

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
