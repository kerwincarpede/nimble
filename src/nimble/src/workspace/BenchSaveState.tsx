import FileText from "../app/FileText";
import { Icon } from "../app/icons";
import type { SaveState } from "./useWorkspaces";

export function BenchSaveStatus({ save }: { save: SaveState }) {
  if (save.state === "saved") return <span className="bench-saved"><Icon name="check" />Saved</span>;
  if (save.state === "saving") return <span>Saving…</span>;
  const message = save.state === "waiting" ? `not saved yet: ${save.problem}` : `not saved: ${save.message}`;
  return <span className="bad"><FileText text={message} /></span>;
}

export function BenchSaveRecovery({ save, onRetry, onDiscard }: {
  save: SaveState;
  onRetry: () => void;
  onDiscard: () => void;
}) {
  if (save.state !== "failed" && save.state !== "waiting") return null;
  return (
    <div className="row">
      {save.state === "failed" && <button type="button" className="btn sm" onClick={onRetry}>Retry save</button>}
      <button type="button" className="btn sm ghost" onClick={onDiscard}>Discard unsaved edits</button>
    </div>
  );
}
