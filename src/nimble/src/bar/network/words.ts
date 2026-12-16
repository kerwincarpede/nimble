import type { NetworkConnection, NetworkKind } from "./api";

const KIND_NAME: Record<NetworkKind, string> = { wifi: "Wi-Fi", wired: "Wired", other: "Connected", offline: "Offline" };

const SIGNAL = ["Weak", "Fair", "Good", "Excellent"];

const UNITS = ["KB/s", "MB/s", "GB/s"];

export function kindName(kind: NetworkKind): string {
  return KIND_NAME[kind];
}

export function signalWord(strength: number | null): string | null {
  return strength === null ? null : SIGNAL[strength - 1] ?? null;
}

export function networkSummary(connection: NetworkConnection): string {
  const signal = signalWord(connection.strength);
  return [
    `Network: ${kindName(connection.kind)}`,
    connection.name,
    signal && `${signal.toLowerCase()} signal`,
  ].filter(Boolean).join(", ");
}

export function speedParts(bytesPerSecond: number): { value: string; unit: string } {
  let value = bytesPerSecond / 1000;
  let unit = 0;
  while (value >= 999.5 && unit < UNITS.length - 1) {
    value /= 1000;
    unit += 1;
  }
  const digits = value > 0 && value < 99.95 ? 1 : 0;
  return { value: value.toLocaleString(undefined, { minimumFractionDigits: digits, maximumFractionDigits: digits }), unit: UNITS[unit] };
}
