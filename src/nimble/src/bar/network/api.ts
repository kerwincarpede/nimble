import { invoke } from "@tauri-apps/api/core";

export type NetworkKind = "wifi" | "wired" | "other" | "offline";

export type NetworkNameAccess = "ask" | "refused";

export interface NetworkConnection {
  kind: NetworkKind;
  name: string | null;
  strength: number | null;
  address: string | null;
  nameAccess: NetworkNameAccess | null;
}

export interface NetworkSpeed {
  download: number;
  upload: number;
}

export interface NetworkReading {
  revision: number;
  connection: NetworkConnection | null;
  wifiOn: boolean | null;
  speed: NetworkSpeed | null;
}

export function networkReadingEvent(label: string): string {
  return `bar://network-reading/${label}`;
}

export function networkReading(): Promise<NetworkReading> {
  return invoke("network_reading");
}

export function openNetworkSettings(): Promise<void> {
  return invoke("open_network_settings");
}

export function setWifiOn(on: boolean): Promise<void> {
  return invoke("set_wifi_on", { on });
}

export function showNetworkName(): Promise<void> {
  return invoke("show_network_name");
}
