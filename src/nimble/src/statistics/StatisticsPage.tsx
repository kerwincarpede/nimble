import type { KeyboardEvent } from "react";
import Dialog from "../app/Dialog";
import { Icon } from "../app/icons";
import { advances } from "./advances";
import HelpImprove from "./HelpImprove";
import { useStatistics } from "./useStatistics";
import "../onboarding/onboarding.css";

export const STATISTICS_TITLE = "Help improve Nimble";

export default function StatisticsPage({ onClose }: { onClose: () => void }) {
  const statistics = useStatistics({ asking: true });
  const proceed = async () => {
    if (!statistics.busy && await statistics.confirm()) onClose();
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (!advances(event)) return;
    event.preventDefault();
    void proceed();
  };
  return (
    <Dialog title="Usage statistics" page="titled" className="ob" onClose={onClose} onKeyDown={onKeyDown}
      headerActions={<button type="button" className="icon-btn" aria-label="Close" onClick={onClose}><Icon name="x" /></button>}
      footer={<button type="button" className="btn ink" data-autofocus aria-disabled={statistics.busy || undefined} onClick={() => void proceed()}>Continue <kbd className="kc xs" aria-hidden="true">Enter</kbd></button>}>
      <div className="dlg-body ob-body">
        <div className="ob-pane wide">
          <div className="ob-heading"><h3>{STATISTICS_TITLE}</h3><p>A small daily summary shows which parts of Nimble people use and where it goes wrong.</p></div>
          <HelpImprove statistics={statistics} />
        </div>
      </div>
    </Dialog>
  );
}
