import { useState } from "react";
import { PanelHeader } from "../panels/PanelHeader";
import { PowerSwitch } from "../panels/PowerSwitch";
import { openBluetoothSettings, setBluetoothConnected, setBluetoothOn, type BluetoothDevice } from "./api";
import { DeviceKindIcon } from "./BluetoothIcon";
import { useBluetoothReading } from "../readings";
import { deviceStatus, stateNote } from "./words";
import "../device/device-panel.css";
import "./bluetooth-panel.css";

interface Attempt {
  connecting: boolean;
  failure: string | null;
}

function DeviceRow({ device }: { device: BluetoothDevice }) {
  const [attempt, setAttempt] = useState<Attempt | null>(null);
  const { id, name, connected } = device;
  const busy = attempt !== null && attempt.failure === null;
  const failure = attempt?.failure;
  if (failure && attempt.connecting === connected) setAttempt(null);
  const action = connected ? "Disconnect" : "Connect";
  const toggle = () => {
    if (busy) return;
    const connecting = !connected;
    setAttempt({ connecting, failure: null });
    setBluetoothConnected(id, connecting)
      .then(() => setAttempt(null))
      .catch((error: unknown) => setAttempt({ connecting, failure: String(error) }));
  };
  return (
    <li className="bar-bluetooth-device" data-connected={connected || undefined}>
      <span className="bar-bluetooth-kind"><DeviceKindIcon kind={device.kind} /></span>
      <span className="bar-bluetooth-words">
        <strong title={name}>{name}</strong>
        <span>{deviceStatus(device)}</span>
      </span>
      {(device.switchable || busy) && (
        <button type="button" className="bar-btn" aria-label={busy ? undefined : `${action} ${name}`} aria-disabled={busy || undefined} onClick={toggle}>
          {busy ? attempt.connecting ? "Connecting…" : "Disconnecting…" : action}
        </button>
      )}
      {failure && <p className="bar-device-error" role="alert">{failure}</p>}
    </li>
  );
}

export function BluetoothPanel() {
  const bluetooth = useBluetoothReading()?.bluetooth;
  const [failure, setFailure] = useState<string | null>(null);
  const openSettings = () => {
    setFailure(null);
    openBluetoothSettings().catch((error: unknown) => setFailure(String(error)));
  };
  const note = bluetooth ? stateNote(bluetooth) : "Bluetooth unavailable";
  const switchable = bluetooth && bluetooth.state !== "waiting" && bluetooth.state !== "refused";
  return (
    <div className="bar-device-detail">
      <PanelHeader title="Bluetooth">
        {switchable && <PowerSwitch label="Bluetooth" on={bluetooth.state !== "off"} onTurn={setBluetoothOn} onFailure={setFailure} />}
      </PanelHeader>
      {bluetooth && bluetooth.devices.length > 0 && <ul className="bar-bluetooth-devices" aria-label="Paired devices">
        {bluetooth.devices.map((device) => <DeviceRow key={device.id} device={device} />)}
      </ul>}
      {note && <p className="bar-device-card-note">{note}</p>}
      <button type="button" className="bar-btn bar-bluetooth-settings" onClick={openSettings}>Open Bluetooth settings</button>
      {failure && <p className="bar-device-error" role="alert">{failure}</p>}
    </div>
  );
}
