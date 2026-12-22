import { useId } from "react";
import { Switch } from "../app/controls";
import Disclosure from "../app/Disclosure";
import FileText from "../app/FileText";
import type { Statistics } from "./useStatistics";
import "./statistics.css";

export default function ShareStatistics({ statistics }: { statistics: Statistics }) {
  const { status, preview, loaded, busy, problem, share } = statistics;
  const about = useId();
  const reason = useId();
  const blocked = status?.doNotTrack === true;
  const quiet = status !== null && !status.sends;
  return (
    <>
      <section className="set-group">
        <div className="set-row">
          <div>
            <b>Share usage statistics</b>
            <p id={about}>Sends one small summary a day. Turning it off also deletes the counts on this computer.</p>
          </div>
          <Switch label="Share usage statistics" checked={status?.share ?? false} disabled={busy || blocked || !status} describedBy={blocked ? `${about} ${reason}` : about} onChange={(on) => void share(on)} />
        </div>
      </section>
      {blocked && <p id={reason} className="notice info" role="note"><span>Sharing stays off because <code>DO_NOT_TRACK</code> is set on this computer. Remove it and restart Nimble to use this switch.</span></p>}
      {quiet && !blocked && <p className="notice info" role="note"><span>This copy of Nimble isn’t a published release, so it never sends a summary.</span></p>}
      {loaded && !status && <p className="msg bad" role="alert">Couldn’t read whether statistics are shared.</p>}
      {problem && <p className="msg bad" role="alert"><FileText text={problem} /></p>}
      <Disclosure title="See the summary" summary="JSON">
        {preview === null
          ? <p>{loaded ? "Couldn’t make the summary." : "Making the summary…"}</p>
          : <>
            <p>{status?.share ? "This is the whole summary as it stands now." : "Nothing is sent while sharing is off. This is what a summary would hold."}</p>
            <pre className="stats-preview" tabIndex={0} role="region" aria-label="Usage summary">{preview}</pre>
          </>}
      </Disclosure>
    </>
  );
}
