import { workspaceLabels } from "./labels";
import { useLeaders } from "../leader/useLeaders";
import { useHost, waylandKeys } from "../app/platform";
import { GESTURE_OFF, gestureBindings, gestureLabel, isSwipe, swipesKept } from "./gestures";
import { DEFAULT_CYCLE_LAYOUT, DEFAULT_TOGGLE_NIMBLE, chordId, defaultCycleActive, defaultToggleActive, describe } from "./keyBindings";
import KeySheet from "./KeySheet";
import { boundNow, currentStyle, styleSummary, type BoundKey, type StyleContext } from "./keyStyles";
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
  const context: StyleContext = { platform, layout, portal: waylandKeys(host), workspaces: snapshot?.workspaces.map(({ name }) => name) ?? [], labels: workspaceLabels(snapshot?.workspaces ?? []), leaderKeys: snapshot?.leaderKeys ?? [] };
  const current = currentStyle(tiling, context);
  const builtIn = (active: boolean, chord: string, command: string): BoundKey[] => (active
    ? [{ group: "Other", chord, command, label: describe(command).replace(/^./, (first) => first.toUpperCase()) }] : []);
  const kept = swipesKept(snapshot?.status);
  const bound = [
    ...boundNow(tiling, current, context).map((key) => (current ? key : { ...key, own: false })),
    ...builtIn(defaultToggleActive(tiling, platform), DEFAULT_TOGGLE_NIMBLE, "toggle-nimble"),
    ...builtIn(defaultCycleActive(tiling, platform), DEFAULT_CYCLE_LAYOUT, "cycle-layout"),
    ...gestureBindings(tiling, platform)
      .filter(({ chord, value }) => value !== GESTURE_OFF && (!isSwipe(chord) || (tiling?.pointer?.swipes === true && !kept.has(chordId(chord)))))
      .map(({ chord, value, own }): BoundKey => ({
        group: "Mouse", chord, command: typeof value === "string" ? value : value.run,
        label: gestureLabel(value), own, value,
      })),
  ];
  return <KeySheet bound={bound} leaders={config?.leaders ?? []} platform={platform} layout={layout} modifier={current?.modifier}
    note={current ? styleSummary(current, platform) : undefined} onClose={onClose} />;
}
