import { useState } from "react";
import { PanelHeader } from "../panels/PanelHeader";
import { openTeams, type TeamsUnread } from "./api";
import { useTeamsReading } from "./useTeamsReading";
import { stateName } from "./words";
import "../device/device-panel.css";
import "./teams-panel.css";

function unreadValue({ any, count }: TeamsUnread) {
  return any ? count ?? "Yes" : "None";
}

export function TeamsPanel() {
  const status = useTeamsReading()?.status;
  const [failure, setFailure] = useState<string | null>(null);
  const open = () => {
    setFailure(null);
    openTeams().catch((error: unknown) => setFailure(String(error)));
  };
  return (
    <div className="bar-device-detail">
      <PanelHeader title="Teams" />
      {status ? <p className="bar-teams-status">{stateName(status)}</p> : <p className="bar-device-card-note">Teams status unavailable</p>}
      {status?.unread && <dl className="bar-device-facts bar-teams-facts">
        <div><dt>Unread items</dt><dd>{unreadValue(status.unread)}</dd></div>
      </dl>}
      <button type="button" className="bar-btn bar-teams-open" onClick={open}>Open Teams</button>
      {failure && <p className="bar-device-error" role="alert">{failure}</p>}
    </div>
  );
}
