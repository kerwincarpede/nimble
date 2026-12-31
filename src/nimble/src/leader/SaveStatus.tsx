import FileText from "../app/FileText";
import { Icon } from "../app/icons";
import { notSaved } from "./navigation";
import { useAutosave, useSaveBlock, useShowsStatus } from "./useAutosave";
import { useLeaders } from "./useLeaders";

function brokenFile(error: string): string {
  return /[^\\/:]+\.toml(?=: | has a mistake)/.exec(error)?.[0].trim() ?? "the configuration";
}

export default function SaveStatus() {
  const { config, dirty, changedOutside, error, recoveredFrom, reload } = useLeaders();
  const [autosave] = useAutosave();
  const { reason, choosing } = useSaveBlock();
  useShowsStatus();
  const blocker = dirty || changedOutside || error ? reason : null;
  if (!autosave || !config || !blocker || choosing) return null;
  const shown = recoveredFrom && error?.includes("Nimble saves nothing") ? `fix ${brokenFile(error)} in your editor first.` : blocker;
  return (
    <span className="save-state warn" role="status">
      <Icon name="warn" />
      <span className="save-why">
        <FileText text={notSaved(shown)} />
        {changedOutside && <> <button type="button" className="link-btn" onClick={reload}>Reload</button></>}
      </span>
    </span>
  );
}
