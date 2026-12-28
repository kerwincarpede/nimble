import type { CSSProperties } from "react";
import Disclosure from "../app/Disclosure";
import { Icon } from "../app/icons";
import type { Activation, Profile } from "./api";
import { itemState, runSummary, settledCount } from "./run";

interface Props {
  activation: Activation;
  profile?: Profile;
  busy: boolean;
  onCancel: () => void;
  onDone: () => void;
  onRecover?: (itemId: string) => void;
}

export default function RunProgress({ activation, profile, busy, onCancel, onDone, onRecover }: Props) {
  const restore = activation.mode === "restore";
  const switching = activation.mode === "switch";
  const running = activation.state === "running" || activation.state === "cancelling";
  const summary = runSummary(activation);
  const settled = settledCount(activation);
  const count = activation.items.length;
  const current = activation.items.find(({ result }) => result.state === "running");
  const runLabel = restore ? `Rearranging ${activation.profileName}…` : switching ? `Switching to ${activation.profileName}…` : `Launching ${activation.profileName}…`;
  const failed = activation.items.find(({ id, result }) => result.state === "failed" && profile?.items.some((item) => item.id === id));
  const rerun = failed && profile?.rerunOnSwitch?.includes(failed.id);
  const recoveryLabel = profile?.items.find(({ id }) => id === failed?.id)?.label;

  return (
    <section className={`wi-sec run bench-run-card${running ? " running" : ""}`}
      aria-label={restore ? "Rearranging windows" : switching ? "Switching Bench" : "Launch progress"}>
      {count > 0 && (
        <div className="rail" style={{ "--n": count } as CSSProperties} aria-hidden="true">
          {activation.items.map((item) => <span key={item.id} className={`tick ${itemState(item, restore).tone}`}><i /></span>)}
        </div>
      )}
      <div className="run-foot">
        {running ? (
          <>
            <p className="run-sum" role="status">
              <span className="spin" />
              <span>{activation.state === "cancelling" ? "Finishing this step…" : runLabel}
                {count > 0 && ` ${settled} of ${count}`}
                {current && activation.state === "running" && ` · ${current.label}`}
              </span>
            </p>
            <button type="button" className="btn sm" disabled={busy || activation.state === "cancelling"} onClick={onCancel}>Stop</button>
          </>
        ) : (
          <>
            <p className={`run-sum${summary.bad ? " bad" : ""}`} role="status">
              <Icon name={summary.bad ? "warn" : "check"} />
              {summary.text}
            </p>
            <button type="button" className="btn sm" onClick={onDone}>Done</button>
          </>
        )}
      </div>
      {count > 0 && <Disclosure className="bench-run-results" title={`Step results (${count})`}>
        <ol className="run-list" aria-label={restore ? "Windows" : "Things opening"}>
          {activation.items.map((item) => {
            const state = itemState(item, restore);
            return (
              <li key={item.id} className={state.tone}>
                <span className="st-dot" aria-hidden="true" />
                <span className="run-name">{item.label}</span>
                <span className="run-st">{state.text}</span>
              </li>
            );
          })}
        </ol>
      </Disclosure>}
      {!running && failed && recoveryLabel && <div className="bench-run-recovery">
        <p>Fix <strong>{recoveryLabel}</strong>, then <strong>{rerun ? "Switch" : "Launch"}</strong>{rerun ? "." : " again."}</p>
        {onRecover && <button type="button" className="link-btn" onClick={() => onRecover(failed.id)}>Show {recoveryLabel}</button>}
      </div>}
    </section>
  );
}
