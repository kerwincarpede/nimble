import { useId } from "react";
import { Icon } from "../app/icons";
import { WorkspaceFace, type SlotFace } from "./WorkspaceFace";
import type { WorkspaceSlot } from "./workspaces";

export interface WorkspaceButtonProps {
  slot: WorkspaceSlot;
  onSwitch: (name: string) => void;
  onOverview: (trigger: HTMLButtonElement) => void;
  overviewOpen: boolean;
  face?: SlotFace;
  repeated?: boolean;
  still?: boolean;
}

function LiveWorkspaceButton({ slot, onSwitch, onOverview, overviewOpen, face = "number", repeated = false }: Omit<WorkspaceButtonProps, "still">) {
  const descriptionId = useId();
  const { current, showingElsewhere, workspace } = slot;
  const label = `Workspace ${workspace.name}`;
  const position = current ? "Current on this display" : showingElsewhere ? "Showing on another display" : null;
  const windows = `${workspace.windows} ${workspace.windows === 1 ? "window" : "windows"}`;
  const description = position ? `${position}. ${windows}` : windows;

  return (
    <button
      type="button"
      className="bar-slot bar-workspace"
      onClick={(event) => current ? onOverview(event.currentTarget) : onSwitch(workspace.name)}
      data-panel-trigger={current || undefined}
      aria-haspopup={current ? "dialog" : undefined}
      aria-expanded={current ? overviewOpen : undefined}
      aria-label={label}
      aria-describedby={descriptionId}
      aria-current={current || undefined}
      title={`${label} · ${description}`}
      data-showing-elsewhere={showingElsewhere || undefined}
      data-occupied={workspace.windows > 0 || undefined}
      data-face={face === "number" ? undefined : face}
      data-repeated={repeated || undefined}
    >
      <span id={descriptionId} hidden>{description}</span>
      <WorkspaceFace slot={slot} face={face} />
    </button>
  );
}

export function WorkspaceButton({ still = false, ...props }: WorkspaceButtonProps) {
  if (!still) return <LiveWorkspaceButton {...props} />;
  const { face = "number", repeated = false, slot: { current, showingElsewhere, workspace } } = props;
  return (
    <button
      type="button"
      className="bar-slot bar-workspace"
      aria-current={current || undefined}
      data-showing-elsewhere={showingElsewhere || undefined}
      data-occupied={workspace.windows > 0 || undefined}
      data-face={face === "number" ? undefined : face}
      data-repeated={repeated || undefined}
    >
      <WorkspaceFace slot={props.slot} face={face} />
    </button>
  );
}

const MANAGEMENT_OFF = "Window management is off. Turn it on from Workspaces in Nimble.";

export function ManagementOff() {
  return <span className="bar-status" role="img" aria-label={MANAGEMENT_OFF} title={MANAGEMENT_OFF}><Icon name="tilesOff" /></span>;
}
