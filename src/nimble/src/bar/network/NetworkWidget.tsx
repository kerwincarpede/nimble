import { memo, useContext, type ReactNode } from "react";
import { NETWORK_SOURCE, NetworkConnectionContext, NetworkReadingContext } from "../readings";
import { useBarReading } from "../useBarReading";
import type { NetworkReading } from "./api";
import { NetworkGlyph, NetworkIcon } from "./NetworkIcon";
import { networkSummary } from "./words";
import "./network.css";

function ProvidedNetworkReadings({ reading, children }: { reading: NetworkReading | null; children: ReactNode }) {
  return (
    <NetworkConnectionContext value={reading?.connection ?? null}>
      <NetworkReadingContext value={reading}>{children}</NetworkReadingContext>
    </NetworkConnectionContext>
  );
}

function LiveNetworkReadings({ enabled, children }: { enabled: boolean; children: ReactNode }) {
  return <ProvidedNetworkReadings reading={useBarReading(NETWORK_SOURCE, enabled)}>{children}</ProvidedNetworkReadings>;
}

export function NetworkReadings({ enabled = true, value, children }: { enabled?: boolean; value?: NetworkReading; children: ReactNode }) {
  if (value !== undefined) return <ProvidedNetworkReadings reading={value}>{children}</ProvidedNetworkReadings>;
  return <LiveNetworkReadings enabled={enabled}>{children}</LiveNetworkReadings>;
}

export const NetworkWidget = memo(function NetworkWidget({ glyph = false, expanded, onOpen }: {
  glyph?: boolean;
  expanded: boolean;
  onOpen: (trigger: HTMLButtonElement) => void;
}) {
  const connection = useContext(NetworkConnectionContext);
  if (!connection) return null;
  const title = networkSummary(connection);
  return (
    <button type="button" className="bar-slot bar-device-widget bar-network" aria-label={title} title={title}
      data-glyph={glyph || undefined} data-connection={connection.kind}
      aria-haspopup="dialog" aria-expanded={expanded} data-panel-trigger onClick={(event) => onOpen(event.currentTarget)}>
      {glyph ? <NetworkGlyph connection={connection} /> : <NetworkIcon connection={connection} />}
    </button>
  );
});
