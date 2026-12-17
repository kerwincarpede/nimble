import { useContext, type ReactNode } from "react";
import type { AiUsage } from "./ai-usage/api";
import { AiUsageReadings } from "./ai-usage/AiUsageWidget";
import type { DeviceReading } from "./device/api";
import { DeviceReadings } from "./device/deviceReadings";
import { DeviceReadingsContext } from "./device/useDeviceReading";
import type { BluetoothReading } from "./bluetooth/api";
import { BluetoothReadings } from "./bluetooth/BluetoothWidget";
import type { NetworkReading } from "./network/api";
import { NetworkReadings } from "./network/NetworkWidget";
import type { TeamsReading } from "./teams/api";
import { TeamsReadings } from "./teams/TeamsWidget";
import type { GithubReading } from "./github/api";
import { GithubReadings } from "./github/GithubWidget";
import type { SystemReading } from "./system/api";
import { SystemReadings } from "./system/SystemWidget";

const SAMPLE_DEVICE: DeviceReading = {
  revision: 1,
  clock: { time: "9:41", minuteMs: Date.UTC(2026, 5, 9, 9, 41), offsetSeconds: 0, firstWeekday: 1 },
  battery: { percent: 82, power: { kind: "discharging", minutes: 320 } },
  audio: { outputId: 1, name: "Speakers", volume: 60, volumeSettable: true, muted: false, muteSettable: true },
  displayAwake: null,
};

const SAMPLE_SYSTEM: SystemReading = {
  revision: 1,
  cpuPercent: 18,
  cpuHistory: [],
  memory: { usedBytes: 20 * 1024 ** 3, totalBytes: 32 * 1024 ** 3, usedPercent: 62 },
  detail: null,
};

const SAMPLE_AI: AiUsage = {
  revision: 1,
  summary: {
    percent: 64, tone: "ok", stale: false, ageMinutes: 0, provider: "Claude", limit: "Weekly",
    balances: [{ id: "claude", provider: "claude", name: "Claude", percent: 64, tone: "ok", stale: false, ageMinutes: 0, limit: "Weekly" }],
  },
  providers: null,
  refresh: { configured: true, running: false },
  display: "byProvider",
};

const SAMPLE_DEVICE_READINGS = (() => {
  const readings = new DeviceReadings();
  readings.observe(SAMPLE_DEVICE);
  return readings;
})();

const SAMPLE_NETWORK: NetworkReading = {
  revision: 1,
  connection: { kind: "wifi", name: "Home", strength: 4, address: "192.168.1.20", nameAccess: null },
  speed: null,
};

const SAMPLE_BLUETOOTH: BluetoothReading = {
  revision: 1,
  bluetooth: {
    state: "connected",
    devices: [{ id: "headphones", name: "Headphones", kind: "audio", connected: true, battery: 80, switchable: true }],
  },
};

const SAMPLE_TEAMS: TeamsReading = {
  revision: 1,
  status: { running: true, inCall: false, unread: { any: true, count: 3 } },
};

const SAMPLE_GITHUB: GithubReading = {
  revision: 1,
  status: "ready",
  login: "kerwincarpede",
  checkedAt: null,
  repositories: [],
};

export function SampleReadings({ children }: { children: ReactNode }) {
  if (useContext(DeviceReadingsContext) === SAMPLE_DEVICE_READINGS) return <>{children}</>;
  return (
    <DeviceReadingsContext.Provider value={SAMPLE_DEVICE_READINGS}>
      <SystemReadings value={SAMPLE_SYSTEM}>
        <AiUsageReadings value={SAMPLE_AI}>
          <NetworkReadings value={SAMPLE_NETWORK}>
            <BluetoothReadings value={SAMPLE_BLUETOOTH}>
              <TeamsReadings value={SAMPLE_TEAMS}>
                <GithubReadings value={SAMPLE_GITHUB}>{children}</GithubReadings>
              </TeamsReadings>
            </BluetoothReadings>
          </NetworkReadings>
        </AiUsageReadings>
      </SystemReadings>
    </DeviceReadingsContext.Provider>
  );
}
