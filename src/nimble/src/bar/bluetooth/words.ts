import type { Bluetooth, BluetoothDevice, BluetoothState } from "./api";

const STATE_WORD: Record<BluetoothState, string> = {
  waiting: "Waiting for permission",
  refused: "Not allowed",
  off: "Off",
  on: "On",
  connected: "Connected",
};

function withBattery({ name, battery }: BluetoothDevice): string {
  return battery === null ? name : `${name} (${battery}%)`;
}

export function bluetoothSummary({ state, devices }: Bluetooth): string {
  const connected = devices.filter((device) => device.connected).map(withBattery);
  const to = state === "connected" && connected.length > 0 ? ` to ${connected.join(", ")}` : "";
  return `Bluetooth: ${STATE_WORD[state]}${to}`;
}

export function deviceStatus({ connected, battery }: BluetoothDevice): string {
  if (!connected) return "Not connected";
  return battery === null ? "Connected" : `Connected, ${battery}% battery`;
}

export function stateNote({ state, devices }: Bluetooth): string | null {
  if (state === "waiting") return "To see your devices, choose Allow when macOS asks whether Nimble may use Bluetooth.";
  if (state === "refused") return "To see your devices, allow Nimble under Privacy & Security → Bluetooth in System Settings.";
  if (state === "off") return "Bluetooth is off. Turn it on in Bluetooth settings.";
  if (devices.length === 0) return "No paired devices. Pair one in Bluetooth settings.";
  return devices.every((device) => device.switchable) ? null : "Nimble can’t connect or disconnect some of these devices. Use Bluetooth settings for those.";
}
