import { memo, type ReactNode } from "react";
import type { NetworkReading } from "./api";
import { NetworkGlyph, NetworkIcon } from "./NetworkIcon";
import { NetworkReadingContext, useNetworkReading, useNetworkSubscription } from "./useNetworkReading";
import { networkSummary } from "./words";
import "./network.css";

function LiveNetworkReadings({ enabled, children }: { enabled: boolean; children: ReactNode }) {
  return <NetworkReadingContext.Provider value={useNetworkSubscription(enabled)}>{children}</NetworkReadingContext.Provider>;
}

export function NetworkReadings({ enabled = true, value, children }: { enabled?: boolean; value?: NetworkReading; children: ReactNode }) {
  if (value !== undefined) return <NetworkReadingContext.Provider value={value}>{children}</NetworkReadingContext.Provider>;
  return <LiveNetworkReadings enabled={enabled}>{children}</LiveNetworkReadings>;
}

export const NetworkWidget = memo(function NetworkWidget({ glyph = false, expanded, onOpen }: {
  glyph?: boolean;
  expanded: boolean;
  onOpen: (trigger: HTMLButtonElement) => void;
}) {
  const connection = useNetworkReading()?.connection;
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
