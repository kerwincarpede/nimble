import { useEffect, useState } from "react";
import { PanelHeader } from "../panels/PanelHeader";
import { PowerSwitch } from "../panels/PowerSwitch";
import { openNetworkSettings, setWifiOn, showNetworkName, type NetworkConnection, type NetworkSpeed } from "./api";
import { useNetworkReading } from "../readings";
import { kindName, signalWord, speedParts } from "./words";
import "../device/device-panel.css";
import "./network-panel.css";

function SpeedReading({ label, arrow, bytes }: { label: string; arrow: string; bytes: number | undefined }) {
  const speed = bytes === undefined ? null : speedParts(bytes);
  return (
    <div>
      <dt><svg className="bar-glyph" viewBox="0 0 16 16" aria-hidden="true"><path d={arrow} /></svg>{label}</dt>
      <dd>{speed ? <>{speed.value} <small>{speed.unit}</small></> : "—"}</dd>
    </div>
  );
}

function Speeds({ speed }: { speed: NetworkSpeed | null }) {
  return (
    <dl className="bar-network-speeds" aria-label="Speed now">
      <SpeedReading label="Download" arrow="M8 2.8v9.6M4.2 8.8 8 12.6l3.8-3.8" bytes={speed?.download} />
      <SpeedReading label="Upload" arrow="M8 13.2V3.6M4.2 7.2 8 3.4l3.8 3.8" bytes={speed?.upload} />
    </dl>
  );
}

const SPEED_WAIT_MS = 4000;

function useWaitedForSpeed() {
  const [waited, setWaited] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setWaited(true), SPEED_WAIT_MS);
    return () => clearTimeout(timer);
  }, []);
  return waited;
}

function title({ kind, name }: NetworkConnection) {
  return kind === "offline" ? "No connection" : name ?? kindName(kind);
}

export function NetworkPanel() {
  const reading = useNetworkReading();
  const [opened] = useState(reading);
  const waited = useWaitedForSpeed();
  const speed = reading && (reading !== opened || waited) ? reading.speed : null;
  const [failure, setFailure] = useState<string | null>(null);
  const run = (action: () => Promise<void>) => {
    setFailure(null);
    action().catch((error: unknown) => setFailure(String(error)));
  };
  const connection = reading?.connection;
  const signal = connection ? signalWord(connection.strength) : null;
  const facts = connection ? [
    { name: "Connection", value: connection.name && connection.kind !== "other" ? kindName(connection.kind) : null },
    { name: "Signal", value: signal },
    { name: "IP address", value: connection.address },
  ].filter(({ value }) => value !== null) : [];
  return (
    <div className="bar-device-detail">
      <PanelHeader title="Network">
        {typeof reading?.wifiOn === "boolean" && <PowerSwitch label="Wi-Fi" shownLabel on={reading.wifiOn} onTurn={setWifiOn} onFailure={setFailure} />}
      </PanelHeader>
      {connection ? <p className="bar-network-name">{title(connection)}</p> : <p className="bar-device-card-note">Network unavailable</p>}
      {facts.length > 0 && <dl className="bar-device-facts bar-network-facts">
        {facts.map(({ name, value }) => <div key={name}><dt>{name}</dt><dd>{value}</dd></div>)}
      </dl>}
      {connection && connection.kind !== "offline" && (speed || !waited) && <Speeds speed={speed} />}
      {connection?.nameAccess === "ask" && <div className="bar-network-ask">
        <p className="bar-device-card-note">macOS shares the network’s name only with apps allowed to use your location.</p>
        <button type="button" className="bar-btn" onClick={() => run(showNetworkName)}>Show network name</button>
      </div>}
      {connection?.nameAccess === "refused" && <p className="bar-device-card-note">
        To see the network’s name, allow Nimble under Privacy &amp; Security → Location Services in System Settings.
      </p>}
      <button type="button" className="bar-btn bar-network-settings" onClick={() => run(openNetworkSettings)}>Open network settings</button>
      {failure && <p className="bar-device-error" role="alert">{failure}</p>}
    </div>
  );
}
