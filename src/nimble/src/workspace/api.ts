import { invoke } from "@tauri-apps/api/core";
import type { CompositorSupport } from "../app/platform";
import type { WorkspaceLayout } from "../live-workspaces/api";
import type { WorkspaceMode } from "../leader/types";
import type { Action, AppId, CommandSpec, Platform } from "../runtime/types";

export interface RelativeRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface PreferredDisplay {
  name?: string;
  id?: string;
}

export interface Placement {
  id: string;
  itemId: string;
  title: string;
  displayId?: string;
  preferredDisplays?: PreferredDisplay[];
  rect: RelativeRect;
  desk?: string | null;
}

export interface SavedLayout {
  platform: Platform;
  displays: string[];
  displayNames?: Record<string, string>;
  displayWorkAreas?: Record<string, DisplayRect>;
  placements: Placement[];
}

export interface DisplayRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface WorkspaceDisplay {
  id: string;
  name: string;
  workArea: DisplayRect;
  primary: boolean;
  formerName?: string;
  builtIn?: boolean;
  resolution?: [number, number] | null;
  /** The whole display, with the space the menu bar, Dock or panels take. */
  bounds?: DisplayRect;
}

export interface Displays {
  platform: Platform;
  displays: WorkspaceDisplay[];
  wayland: boolean;
  waylandSession?: boolean;
  compositor?: CompositorSupport | null;
  unavailable: string | null;
  supportsWorkspaces?: boolean;
  managesWorkspaces?: boolean;
}

export type GlyphShape = "ring" | "square" | "tri" | "diamond" | "bars" | "cross";

export type WorkspaceLayoutChoice = WorkspaceLayout | "unchanged";

export interface Profile {
  id: string;
  name: string;
  items: Action[];
  layouts?: SavedLayout[];
  waylandCommand?: CommandSpec | null;
  color?: number | null;
  glyph?: GlyphShape | null;
  landingDesk?: string | null;
  rerunOnSwitch?: string[];
  disabledItems?: string[];
  workspaceLayout?: WorkspaceLayout | null;
  workspaceLayouts?: Record<string, WorkspaceLayoutChoice>;
}

export interface InstalledApp {
  name: string;
  fileName?: string;
  otherNames?: string[];
  app: AppId;
  args?: string[];
}

export type CapturedAssignment = { state: "managed"; desk: string; order: number } | { state: "skipped"; reason: string };

export interface OpenWindow {
  id: string;
  app: AppId;
  appName: string;
  assignment?: CapturedAssignment;
  excluded?: boolean;
  title: string;
  displayId: string;
  rect: RelativeRect;
}

export interface AppRule {
  platform?: Platform;
  bundleId?: string;
  appName?: string;
  exe?: string;
  aumid?: string;
  desktopId?: string;
  wmClass?: string;
  label?: string;
}

export type AppPlacementRule = "useWorkspaceLayout" | "floatOnWorkspace" | "excludeFromManagement";

export interface RuleChange {
  label: string | null;
  apps: AppRule[];
  rule: AppPlacementRule;
  remove?: AppRule[];
  /** Text a matching window's title contains, in any case. */
  title?: string;
  /** A Rust regex a matching window's title matches. */
  titleRegex?: string;
  kind?: WindowKind;
  /** The ID of the Workspace new matching windows go to. */
  workspace?: string;
  windows?: "every" | "first";
  /** Percent of the display, 10 to 100. */
  width?: number;
  height?: number;
  /** Points on macOS, pixels elsewhere. */
  minWidth?: number;
  minHeight?: number;
}

export type WindowKind = "normal" | "dialog" | "fixed-size";

export type ReleaseState = "releasing" | "blocked";

export interface PendingExclusionRelease {
  bundleId: string;
  appName: string;
  workspace: string;
  state: ReleaseState;
  reason?: string;
}

export interface BuiltInEntry {
  id: string;
  label: string;
  on: boolean;
}

export interface BuiltInGroup {
  id: string;
  label: string;
  hint: string;
  on: boolean;
  entries: BuiltInEntry[];
}

export interface AppRulesSnapshot {
  folder: string;
  revision: string;
  problem: string | null;
  float: AppRule[];
  exclude: AppRule[];
  builtInExclusions: BuiltInGroup[];
  returnReopenedApps: boolean;
  unlisted: number;
  pendingReleases: PendingExclusionRelease[];
  problems: string[];
}

export interface OpenWindows {
  available: boolean;
  reason: string | null;
  displays: WorkspaceDisplay[];
  windows: OpenWindow[];
}

export interface ActivityEntry {
  at: number;
  mode: WorkspaceMode;
  state: "finished" | "cancelled";
  total: number;
  done: number;
  note: string | null;
  displayFallback?: string;
}

export interface WorkspaceConfig {
  profiles: Profile[];
}

export interface WorkspaceSnapshot {
  folder: string;
  revision: string;
  recoveredFrom: string | null;
  config: WorkspaceConfig;
  profileErrors: Record<string, string>;
}

export type ActivationState = "running" | "cancelling" | "finished" | "cancelled";

export type PlacementResult =
  | { state: "restored"; message: string }
  | { state: "preserved"; message: string }
  | { state: "fallback"; message: string }
  | { state: "unjoined"; message: string; note: string }
  | { state: "skipped"; message: string };

export type LayoutOutcome =
  | { state: "restored"; message: string }
  | { state: "partial"; message: string }
  | { state: "unavailable"; message: string }
  | { state: "failed"; message: string };

export type ItemResult =
  | { state: "pending" | "running" | "cancelled" | "handedOff" | "reused" | "skipped" | "alreadyRequested" | "completed" | "unavailable" }
  | { state: "failed"; reason: string };

export interface ItemProgress {
  id: string;
  label: string;
  result: ItemResult;
  placements?: PlacementResult[];
}

export interface Activation {
  id: number;
  profileId: string;
  profileName: string;
  mode?: WorkspaceMode;
  state: ActivationState;
  items: ItemProgress[];
  layout?: LayoutOutcome | null;
  earlierFailures?: Record<string, Record<string, string>>;
  inBar?: boolean;
}

export type WorkspaceRequest =
  | { kind: "status" }
  | { kind: "load" }
  | { kind: "displays" }
  | { kind: "deskNames" }
  | { kind: "deskIds" }
  | { kind: "deskColors" }
  | { kind: "appRules" }
  | { kind: "excludedApps"; apps: AppId[] }
  | { kind: "saveAppRule"; folder: string; basedOn: string; change: RuleChange }
  | { kind: "saveBuiltInExclusion"; folder: string; basedOn: string; id: string; on: boolean }
  | { kind: "saveReturnReopenedApps"; folder: string; basedOn: string; on: boolean }
  | { kind: "lastApp" }
  | { kind: "activate"; profileId: string; folder: string; basedOn: string }
  | { kind: "switch"; profileId: string; folder: string; basedOn: string }
  | { kind: "restore"; profileId: string; folder: string; basedOn: string }
  | { kind: "activation" }
  | { kind: "cancel"; id: number }
  | { kind: "save"; config: WorkspaceConfig; folder: string; basedOn: string }
  | { kind: "apps" }
  | { kind: "checkApps"; apps: AppId[] }
  | { kind: "appIcons"; apps: AppId[] }
  | { kind: "bundleNames"; bundleIds: string[] }
  | { kind: "openWindows" }
  | { kind: "activity"; profileId: string };

export interface WorkspaceResults {
  status: { profiles: boolean };
  load: WorkspaceSnapshot;
  displays: Displays;
  deskNames: string[];
  deskIds: { id: string; name: string }[];
  deskColors: Record<string, string>;
  appRules: AppRulesSnapshot;
  excludedApps: boolean[];
  saveAppRule: AppRulesSnapshot;
  saveBuiltInExclusion: AppRulesSnapshot;
  saveReturnReopenedApps: AppRulesSnapshot;
  lastApp: InstalledApp | null;
  activate: Activation;
  switch: Activation;
  restore: Activation;
  activation: Activation | null;
  cancel: Activation | null;
  save: WorkspaceSnapshot;
  apps: InstalledApp[];
  checkApps: boolean[];
  appIcons: (string | null)[];
  bundleNames: (string | null)[];
  openWindows: OpenWindows;
  activity: ActivityEntry[];
}

export const ACTIVATION_EVENT = "workspace://activation";
export const ACTIVITY_EVENT = "workspace://activity";

export function workspace<K extends WorkspaceRequest["kind"]>(
  request: Extract<WorkspaceRequest, { kind: K }>,
): Promise<WorkspaceResults[K]> {
  return invoke<WorkspaceResults[K]>("workspace_request", { request });
}
