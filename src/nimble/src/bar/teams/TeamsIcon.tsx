import { Glyph } from "../glyphs/Glyphs";
import type { TeamsStatus } from "./api";
import { teamsState, type TeamsState } from "./words";

const HANDSET = "M6.8 4.2l2.6-.6 1.7 4-2 1.6a11 11 0 0 0 5.7 5.7l1.6-2 4 1.7-.6 2.6a2.4 2.4 0 0 1-2.6 1.9A15.2 15.2 0 0 1 4.9 6.8a2.4 2.4 0 0 1 1.9-2.6z";

function Shape({ state }: { state: TeamsState }) {
  if (state === "call") return <path className="bar-teams-handset" d={HANDSET} />;
  return (
    <g className="bar-teams-app" data-off={state === "off" || undefined}>
      <rect className={`bar-glyph-line${state === "off" ? " bar-glyph-dashed" : ""}`} x="2.8" y="7.2" width="12.8" height="12.8" rx="2.8" />
      <path className="bar-glyph-line" d="M6.6 11.2h5.2M9.2 11.2v5.2" />
      <circle cx="18.6" cy="9.6" r="2" fill="currentColor" stroke="none" />
      <path className="bar-glyph-line" d="M18.8 13.8h2.4v2.6a3.4 3.4 0 0 1-2.4 3.2" />
    </g>
  );
}

export function TeamsIcon({ status }: { status: TeamsStatus }) {
  return (
    <svg className="bar-device-icon bar-teams-icon" viewBox="0 0 24 24" aria-hidden="true">
      <Shape state={teamsState(status)} />
      {status.unread?.any && <circle className="bar-glyph-badge" cx="19.2" cy="4.8" r="4" />}
    </svg>
  );
}

const TONE = { off: "muted", running: undefined, call: "power" } as const;

export function TeamsGlyph({ status }: { status: TeamsStatus }) {
  const state = teamsState(status);
  const badge = status.unread?.any ?? false;
  return (
    <Glyph look={{ key: `teams:${state}:${badge}`, tone: TONE[state], badge }} kind="teams">
      <Shape state={state} />
    </Glyph>
  );
}
