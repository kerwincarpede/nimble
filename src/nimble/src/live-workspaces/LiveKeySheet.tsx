import { useLeaders } from "../leader/useLeaders";
import { useHost, waylandKeys } from "../app/platform";
import { DEFAULT_CYCLE_LAYOUT, DEFAULT_TOGGLE_NIMBLE, defaultCycleActive, defaultToggleActive, describe } from "./keyBindings";
import KeySheet from "./KeySheet";
import { boundNow, currentStyle, STYLE_NAMES, type BoundKey, type StyleContext } from "./keyStyles";
import { useReadKeyLayout } from "./useKeyLayout";
import { useWorkspaceSnapshot } from "./useWorkspaceSnapshot";

export default function LiveKeySheet({ onClose }: { onClose: () => void }) {
  const host = useHost();
  const { platform } = host;
  const { snapshot, error } = useWorkspaceSnapshot();
  const { config } = useLeaders();
  const layout = useReadKeyLayout();
  if (!layout || (!snapshot && !error)) return null;
  const tiling = snapshot?.tiling ?? null;
  const context: StyleContext = { platform, layout, portal: waylandKeys(host), workspaces: snapshot?.workspaces.map(({ name }) => name) ?? [], leaderKeys: snapshot?.leaderKeys ?? [] };
  const current = currentStyle(tiling, context);
  const builtIn = (active: boolean, chord: string, command: string): BoundKey[] => (active
    ? [{ group: "Other", chord, command, label: describe(command).replace(/^./, (first) => first.toUpperCase()) }] : []);
  const bound = [
    ...boundNow(tiling, current, context).map((key) => (current ? key : { ...key, own: false })),
    ...builtIn(defaultToggleActive(tiling, platform), DEFAULT_TOGGLE_NIMBLE, "toggle-nimble"),
    ...builtIn(defaultCycleActive(tiling, platform), DEFAULT_CYCLE_LAYOUT, "cycle-layout"),
  ];
  return <KeySheet bound={bound} leaders={config?.leaders ?? []} platform={platform} layout={layout} modifier={current?.modifier}
    note={current ? `${STYLE_NAMES[current.style]}. Change keys in Workspaces → Keys and Leader Cuts.` : undefined} onClose={onClose} />;
}
