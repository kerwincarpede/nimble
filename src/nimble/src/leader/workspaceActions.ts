import type { IconName } from "../app/icons";
import { PANEL_COMMANDS, WINDOW_COMMANDS, WINDOW_NAMES, windowHint, type WindowCommand } from "../live-workspaces/keyBindings";
import type { Platform } from "../runtime/types";
import { KINDS, type Kind } from "./keymap";
import { DESK_ACTIONS } from "./workspaceLayerModel";

export interface ActionOption {
  value: string;
  label: string;
  hint?: string;
  disabled?: boolean;
}

export interface ActionRow {
  label: string;
  hint: string;
  arrows: (ActionOption & { arrow: string })[];
}

export interface ActionGroup {
  name: string;
  icon: IconName;
  rows: (ActionOption | ActionRow)[];
}

const ARROWS = [["left", "←"], ["down", "↓"], ["up", "↑"], ["right", "→"]] as const;

const windowOption = (platform: Platform) => (command: WindowCommand): ActionOption => ({ value: `window:${command}`, label: WINDOW_NAMES[command], hint: windowHint(command, platform) });
const kindOption = (kind: Kind): ActionOption => ({ value: `kind:${kind}`, label: KINDS.find((entry) => entry.kind === kind)?.does ?? kind });
const arrowRow = (verb: "focus" | "move" | "join", label: string, hint: string): ActionRow => ({
  label, hint, arrows: ARROWS.map(([direction, arrow]) => ({ value: `window:${verb} ${direction}`, label: WINDOW_NAMES[`${verb} ${direction}`], arrow })),
});

const RUN: ActionOption = { value: "run", label: "Run shell command" };

export function workspaceActions({ named, actions, run, platform }: { named: boolean; actions: boolean; run: boolean; platform: Platform }): ActionGroup[] {
  const windowOptions = (commands: readonly WindowCommand[]) => commands.map(windowOption(platform));
  return [
    { name: "Workspaces", icon: "display", rows: DESK_ACTIONS.map((action) => ({ value: `desk:${action.verb}`, label: action.name, disabled: action.named && !named })) },
    { name: "Focus and move", icon: "follow", rows: [
      arrowRow("focus", "Focus", "Go to the neighbouring window"),
      arrowRow("move", "Move", "Swap places or fill an empty zone"),
      arrowRow("join", "Join", "Group with the neighbouring window"),
    ] },
    { name: "Windows", icon: "float", rows: windowOptions(["previous", "next", "resize grow", "resize shrink", "toggle-float", "toggle-fullscreen", "close-window", "close-others"]) },
    { name: "Layout", icon: "tiles", rows: windowOptions(["undo", "redo", "cycle-layout", "choose-layout", "toggle-layout", "balance", "flatten", "rotate-split", "make-main", "more-in-main", "fewer-in-main"]) },
    { name: "Set layout", icon: "tiles", rows: windowOptions(["layout tiles", "layout split", "layout main-and-stack", "layout accordion", "layout scrolling", "layout zones", "layout float"]) },
    { name: "Columns", icon: "rearrange", rows: windowOptions(["column take-in", "column take-out", "column cycle-width", "column maximise", "column centre"]) },
    { name: "Displays", icon: "laptop", rows: windowOptions([
      "focus-display next", "focus-display previous", "focus-display left", "focus-display right", "focus-display up", "focus-display down",
      "send-to-display next", "send-to-display previous", "send-to-display left", "send-to-display right", "send-to-display up", "send-to-display down",
      "workspace-move-to-display next", "workspace-move-to-display previous", "workspace-move-to-display left", "workspace-move-to-display right", "workspace-move-to-display up", "workspace-move-to-display down",
      "workspace-swap-displays next", "workspace-swap-displays previous", "workspace-swap-displays left", "workspace-swap-displays right", "workspace-swap-displays up", "workspace-swap-displays down",
    ]) },
    { name: "Snap", icon: "capture", rows: windowOptions(WINDOW_COMMANDS.filter((command) => command.startsWith("snap "))) },
    ...(platform === "windows" ? [] : [{ name: "Bar panels", icon: "display" as const, rows: windowOptions(PANEL_COMMANDS) }]),
    { name: "Nimble", icon: "gear", rows: windowOptions(["toggle-nimble", "show-keys", "rule-from-window", "service", "bar-focus", "toggle-display-awake", "toggle-pointer-focus", "toggle-pointer-focus on", "toggle-pointer-focus off"]) },
    ...(actions || run ? [{ name: "Open or run", icon: "app" as const, rows: [...(actions ? (["app", "folder", "url", "cmd", "snippet", "snippets", "menu"] as const).map(kindOption) : []), ...(run ? [RUN] : [])] }] : []),
    ...(actions ? [{ name: "Benches", icon: "bench" as const, rows: (["launch", "switch", "rearrange", "back", "reapply"] as const).map(kindOption) }] : []),
  ];
}

export function rowOptions(row: ActionOption | ActionRow): ActionOption[] {
  return "arrows" in row ? row.arrows : [row];
}
