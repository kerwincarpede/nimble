import { useContext, type ReactNode } from "react";
import { AiUsageReadings } from "./ai-usage/AiUsageWidget";
import { BluetoothReadings } from "./bluetooth/BluetoothWidget";
import { DeviceReadings } from "./device/deviceReadings";
import { DeviceReadingsContext } from "./device/useDeviceReading";
import { GithubReadings } from "./github/GithubWidget";
import { NetworkReadings } from "./network/NetworkWidget";
import { SystemReadings } from "./system/SystemWidget";
import { TeamsReadings } from "./teams/TeamsWidget";
import { WIDGET_SAMPLES } from "./widgets";

const SAMPLE_DEVICE_READINGS = (() => {
  const readings = new DeviceReadings();
  readings.observe(WIDGET_SAMPLES.device);
  return readings;
})();

export function SampleReadings({ children }: { children: ReactNode }) {
  if (useContext(DeviceReadingsContext) === SAMPLE_DEVICE_READINGS) return <>{children}</>;
  return (
    <DeviceReadingsContext.Provider value={SAMPLE_DEVICE_READINGS}>
      <SystemReadings value={WIDGET_SAMPLES.system}>
        <AiUsageReadings value={WIDGET_SAMPLES.ai}>
          <NetworkReadings value={WIDGET_SAMPLES.network}>
            <BluetoothReadings value={WIDGET_SAMPLES.bluetooth}>
              <TeamsReadings value={WIDGET_SAMPLES.teams}>
                <GithubReadings value={WIDGET_SAMPLES.github}>{children}</GithubReadings>
              </TeamsReadings>
            </BluetoothReadings>
          </NetworkReadings>
        </AiUsageReadings>
      </SystemReadings>
    </DeviceReadingsContext.Provider>
  );
}
