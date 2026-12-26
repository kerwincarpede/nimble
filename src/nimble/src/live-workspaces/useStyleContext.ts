import { useHost, waylandKeys } from "../app/platform";
import type { WorkspaceSnapshot } from "./api";
import type { StyleContext } from "./keyStyles";
import { workspaceLabels } from "./labels";
import { useKeyLayout } from "./useKeyLayout";

export function useStyleContext(snapshot: WorkspaceSnapshot | null, hyperKey?: string): StyleContext & { labels: string[] } {
  const host = useHost();
  const layout = useKeyLayout();
  const workspaces = snapshot?.workspaces ?? [];
  return {
    platform: host.platform, layout, portal: waylandKeys(host), workspaces: workspaces.map(({ name }) => name), labels: workspaceLabels(workspaces),
    leaderKeys: snapshot?.leaderKeys ?? [], hyperKey,
  };
}
