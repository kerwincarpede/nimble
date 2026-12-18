import { invoke } from "@tauri-apps/api/core";

export type BluetoothState = "waiting" | "refused" | "off" | "on" | "connected";

export type BluetoothDeviceKind = "audio" | "keyboard" | "mouse" | "gamepad" | "phone" | "computer" | "other";

export interface BluetoothDevice {
  id: string;
  name: string;
  kind: BluetoothDeviceKind;
  connected: boolean;
  battery: number | null;
  switchable: boolean;
}

export interface Bluetooth {
  state: BluetoothState;
  devices: BluetoothDevice[];
}

export interface BluetoothReading {
  revision: number;
  bluetooth: Bluetooth | null;
}

export function bluetoothReadingEvent(label: string): string {
  return `bar://bluetooth-reading/${label}`;
}

export function bluetoothReading(): Promise<BluetoothReading> {
  return invoke("bluetooth_reading");
}

export function setBluetoothConnected(id: string, connected: boolean): Promise<void> {
  return invoke("set_bluetooth_connected", { id, connected });
}

export function setBluetoothOn(on: boolean): Promise<void> {
  return invoke("set_bluetooth_on", { on });
}

export function openBluetoothSettings(): Promise<void> {
  return invoke("open_bluetooth_settings");
}
