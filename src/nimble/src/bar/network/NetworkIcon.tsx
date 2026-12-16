import { Glyph } from "../glyphs/Glyphs";
import type { NetworkConnection } from "./api";

const ARCS = [
  "M8.9 14.9a4.4 4.4 0 0 1 6.2 0",
  "M5.9 11.6a8.6 8.6 0 0 1 12.2 0",
  "M2.9 8.3a12.9 12.9 0 0 1 18.2 0",
];
const DOT = <circle cx="12" cy="18.4" r="1.7" fill="currentColor" stroke="none" />;

const WIRED = <path className="bar-glyph-line" d="M4 5h16v10.4h-4V19H8v-3.6H4zM9 5v3.8M12 5v3.8M15 5v3.8" />;

const OTHER = <path className="bar-glyph-line" d="M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17zM3.8 12h16.4M12 3.5c3.6 4.4 3.6 12.6 0 17M12 3.5c-3.6 4.4-3.6 12.6 0 17" />;

function Shape({ kind, strength }: Pick<NetworkConnection, "kind" | "strength">) {
  if (kind === "wired") return WIRED;
  if (kind === "other") return OTHER;
  const offline = kind === "offline";
  const lit = offline ? 0 : (strength ?? ARCS.length + 1) - 1;
  return (
    <>
      <g className="bar-network-waves" data-offline={offline || undefined}>
        {DOT}
        {ARCS.map((arc, index) => <path key={arc} className="bar-glyph-line bar-network-arc" data-on={index < lit || undefined} d={arc} />)}
      </g>
      {offline && <path className="bar-glyph-line bar-network-slash" d="M4.5 3.5l15 17" />}
    </>
  );
}

export function NetworkIcon({ connection }: { connection: NetworkConnection }) {
  return (
    <svg className="bar-device-icon bar-network-icon" viewBox="0 0 24 24" aria-hidden="true">
      <Shape {...connection} />
    </svg>
  );
}

export function NetworkGlyph({ connection }: { connection: NetworkConnection }) {
  const { kind, strength } = connection;
  return (
    <Glyph look={{ key: `network:${kind}:${strength}`, tone: kind === "offline" ? "muted" : undefined, badge: false }} kind="network">
      <Shape {...connection} />
    </Glyph>
  );
}
