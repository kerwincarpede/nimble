import type { ReactNode } from "react";
import { Glyph } from "../glyphs/Glyphs";
import type { BluetoothDeviceKind, BluetoothState } from "./api";

function Shape({ state }: { state: BluetoothState }) {
  return (
    <>
      <path className="bar-glyph-line bar-bluetooth-rune" data-dim={state !== "on" && state !== "connected" || undefined} d="M7.2 7.8l9.6 8.4-4.8 4.3v-17l4.8 4.3-9.6 8.4" />
      {state === "connected" && <g className="bar-bluetooth-link" fill="currentColor"><circle cx="3.8" cy="12" r="1.7" /><circle cx="20.2" cy="12" r="1.7" /></g>}
      {state === "off" && <path className="bar-glyph-line bar-bluetooth-slash" d="M4.5 3.5l15 17" />}
    </>
  );
}

export function BluetoothIcon({ state }: { state: BluetoothState }) {
  return (
    <svg className="bar-device-icon bar-bluetooth-icon" viewBox="0 0 24 24" aria-hidden="true"><Shape state={state} /></svg>
  );
}

export function BluetoothGlyph({ state }: { state: BluetoothState }) {
  const muted = state !== "on" && state !== "connected";
  return (
    <Glyph look={{ key: `bluetooth:${state}`, tone: muted ? "muted" : undefined, badge: false }} kind="bluetooth"><Shape state={state} /></Glyph>
  );
}

const KIND_SHAPE: Record<BluetoothDeviceKind, ReactNode> = {
  audio: <path d="M2.5 10V8a5.5 5.5 0 0 1 11 0v2M2.5 9.5h2v4h-1a1 1 0 0 1-1-1zM13.5 9.5h-2v4h1a1 1 0 0 0 1-1z" />,
  keyboard: <path d="M1.5 4.5h13v7h-13zM4 7h.01M6.7 7h.01M9.3 7h.01M12 7h.01M5 9.3h6" />,
  mouse: <path d="M8 1.8a3.7 3.7 0 0 1 3.7 3.7v5a3.7 3.7 0 0 1-7.4 0v-5A3.7 3.7 0 0 1 8 1.8zM8 4.4v2.2" />,
  gamepad: <path d="M4.8 4.5h6.4c2 0 3.3 2.4 3.3 5.2 0 2.6-2 2.6-3.2.6H4.7c-1.2 2-3.2 2-3.2-.6 0-2.8 1.3-5.2 3.3-5.2zM5.3 6.4v2.2M4.2 7.5h2.2M10.8 7.5h.01" />,
  phone: <path d="M4.7 1.8h6.6v12.4H4.7zM7.2 12h1.6" />,
  computer: <path d="M3 3.2h10v7H3zM1.5 12.8h13" />,
  other: <path d="M5 5.3l6 5.4-3 2.7V2.6l3 2.7-6 5.4" />,
};

export function DeviceKindIcon({ kind }: { kind: BluetoothDeviceKind }) {
  return <svg className="bar-glyph" viewBox="0 0 16 16" aria-hidden="true">{KIND_SHAPE[kind]}</svg>;
}
