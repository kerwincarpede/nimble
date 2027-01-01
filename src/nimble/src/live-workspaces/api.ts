import { invoke } from "@tauri-apps/api/core";
import { runtime } from "../runtime/api";
import type { PendingExclusionRelease, WorkspaceDisplay } from "../workspace/api";
import type { TilingSettings } from "./tiling";
import type { ZoneCommit } from "./zones/commit";
import type { ZoneSettings } from "./zones/presets";

export type ActionTrigger = "enter" | "leave";

export type WorkspaceAction =
  | { command: string }
  | { bench: string }
  | { app: string; label?: string | null }
  | { url: string };

export interface ActionResult {
  ok: boolean;
  message: string;
  atMs: number;
}

export type WorkspaceLayout = "tiles" | "split" | "main-and-stack" | "accordion" | "scrolling" | "zones" | "float";

export interface KnownDisplay {
  id: string;
  name: string;
  otherIds?: string[];
}

export interface NamedWorkspace {
  /** The stable ID other settings use to refer to this Workspace. It stays the same when the Workspace is renamed. */
  id?: string;
  name: string;
  label?: string | null;
  onlyWhenConnected?: boolean;
  color: string | null;
  layout?: WorkspaceLayout | null;
  zoneLayout?: string | null;
  displayLayouts?: Record<string, ZoneSettings>;
  /** The displays to use on this computer, by stable ID or name, in order; empty for the main display. */
  displays: string[];
  enter: WorkspaceAction[];
  leave: WorkspaceAction[];
  keys: { chord: string; scope: "direct" | "service" | "gesture"; command: string }[];
  benches: { name: string; landing: boolean; placements: number }[];
  commands: string[];
}

export interface WorkspaceState {
  name: string;
  displayId: string | null;
  hidden?: boolean;
  fallback: boolean;
  active: boolean;
  focused: boolean;
  members: number;
  parked: number;
  apps?: string[];
  centredApp?: number;
  activeLayout?: WorkspaceLayout;
  zoneWindows?: { zone: string; app: string }[];
}

export interface HookResult {
  at: number;
  ok: boolean;
  code: number | null;
  message: string | null;
}

export type HookName = "workspaceChanged" | "focusChanged";

export interface ManagementStatus {
  ownership: "unsupported" | "disabled" | "permissionRequired" | "conflict" | "workspaceRecipe" | "manager";
  capabilities?: Partial<Record<"management" | "layout" | "drag" | "animation" | "automation" | "pointer", boolean>>;
  pointerUnavailable?: string | null;
  enabled?: boolean;
  paused?: boolean;
  permission?: boolean | null;
  /** What Nimble needs to see and move windows: GNOME Wayland needs Nimble's extension, and Sway, KDE Plasma and Hyprland must answer it. */
  access?: "accessibility" | "gnomeExtension" | "compositor";
  conflict?: string | null;
  recoveryError?: string | null;
  tiledWindows?: number;
  workspaceMode?: "focus" | "isolated" | "recoveryPending";
  workspaceFallbackReason?: string | null;
  shortcutError?: string | null;
  serviceKeyError?: string | null;
  commandError?: string;
  keyActionError?: string | null;
  tilingError?: string | null;
  workspaceError?: string | null;
  loginManagementReason?: string;
  hooks?: Partial<Record<HookName, HookResult>>;
  moveDragRefused?: boolean;
  /** Why this system can't read swipes, once it tried. */
  swipesUnavailable?: string;
  /** The system's own gestures that fire with a bound swipe. */
  swipeClashes?: string[];
  swipesKept?: string[];
  pendingExclusionReleases?: PendingExclusionRelease[];
  displays: (WorkspaceDisplay & { builtIn?: boolean; availableArea?: WorkspaceDisplay["workArea"]; systemBottomInset?: number })[];
  workspaces?: WorkspaceState[];
  knownDisplays?: KnownDisplay[];
  actionResults?: Record<string, { enter: (ActionResult | null)[]; leave: (ActionResult | null)[] }>;
}

export interface WorkspaceSnapshot {
  folder: string;
  revision: string;
  problem: string | null;
  notice: string | null;
  upgraded: boolean;
  upgradeError: string | null;
  benches: string[];
  workspaces: NamedWorkspace[];
  overlay: string;
  tiling: TilingSettings | null;
  leaderKeys: { name: string; key: string }[];
  status: ManagementStatus;
}

export type WorkspaceEdit =
  | { kind: "create"; name: string; label?: string | null; color: string | null; displays: string[]; position: number }
  | { kind: "rename"; name: string; target: string }
  | { kind: "remove"; name: string; target: string | null }
  | { kind: "reorder"; name: string; position: number }
  | { kind: "color"; name: string; color: string | null }
  | { kind: "label"; name: string; label: string | null }
  | { kind: "onlyWhenConnected"; name: string; on: boolean }
  | { kind: "layout"; name: string; layout: WorkspaceLayout | null }
  | { kind: "displays"; name: string; displays: string[] }
  | { kind: "addAction"; name: string; trigger: ActionTrigger; action: WorkspaceAction }
  | { kind: "reorderAction"; name: string; trigger: ActionTrigger; from: number; to: number }
  | { kind: "removeAction"; name: string; trigger: ActionTrigger; index: number }
  | { kind: "overlay"; app: string }
  | { kind: "zones"; update: ZoneCommit };

export type Management =
  | "enable"
  | "disable"
  | "pause"
  | "resume"
  | "recover"
  | "retryRelease"
  | "restore"
  | { switch: string }
  | { forgetDisplay: string }
  | { rememberDisplays: KnownDisplay[] };

export type LiveWorkspaceRequest =
  | { kind: "load" }
  | { kind: "status" }
  | { kind: "edit"; folder: string; basedOn: string; edit: WorkspaceEdit }
  | { kind: "manage"; action: Management }
  | { kind: "runHook"; hook: HookName; saved: boolean }
  | { kind: "recordKeys"; recording: boolean };

export type LiveWorkspaceResults = {
  load: WorkspaceSnapshot;
  status: ManagementStatus;
  edit: WorkspaceSnapshot;
  manage: WorkspaceSnapshot;
  runHook: HookResult;
  recordKeys: null;
};

export function liveWorkspaces<R extends LiveWorkspaceRequest>(request: R): Promise<LiveWorkspaceResults[R["kind"]]> {
  return invoke("live_workspace_request", { request });
}

export function saveTiling(value: TilingSettings, basedOn: string, checkLeaderRevision?: boolean): Promise<{ revision: string }> {
  return runtime({ kind: "saveNamespace", namespace: "tiling", value, basedOn, ...(checkLeaderRevision && { checkLeaderRevision }) });
}
