import { Icon } from "../app/icons";
import type { GuideStep } from "./guideSteps";
import { GUIDE_ID, type Page } from "./page";

export default function SetupChecklist({ steps, canCreate, onOpen, onCreate, onHide }: {
  steps: GuideStep[];
  canCreate: boolean;
  onOpen: (page: Page) => void;
  onCreate: () => void;
  onHide: () => void;
}) {
  const next = steps.findIndex((step) => !step.done);
  const started = steps[0].done;
  return (
    <section className="ws-card wp-card wp-guide" aria-labelledby={GUIDE_ID}>
      <header className="wp-card-h">
        <h2 id={GUIDE_ID} tabIndex={-1}>{started ? "Set up your Workspaces" : "Make your first Workspace"}</h2>
        <span className="wp-card-note">{steps.filter((step) => step.done).length} of {steps.length} done</span>
        <button type="button" className="btn sm ghost" onClick={onHide}>Hide</button>
      </header>
      {!started && <p className="ws-muted">A Workspace is a group of windows you switch to together, with its own key.</p>}
      <ol className="wp-steps" aria-label="Setup steps">
        {steps.map(({ title, done, open }, index) => (
          <li key={title}>
            <button type="button" className={`btn${index === next ? " ink" : ""}`} disabled={open === "create" && !canCreate}
              aria-label={done ? `${title}, done` : title} onClick={() => (open === "create" ? onCreate() : onOpen(open))}>
              {done ? <Icon name="check" /> : <span className="wp-step-n" aria-hidden="true">{index + 1}</span>}{title}
            </button>
          </li>
        ))}
      </ol>
    </section>
  );
}
