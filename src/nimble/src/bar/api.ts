import type { WorkspaceLayout } from "../live-workspaces/api";
import { invoke } from "@tauri-apps/api/core";
import type { StoredPreset } from "./preset";
import type { Platform } from "../runtime/types";

export type BarLayout = "capsules" | "centre-wing" | "full" | "rail-left" | "rail-right" | "notch-tab" | "bottom";

export interface BarWidgetSetting {
  id: string;
  enabled: boolean;
}

export interface BarDisplay {
  id: string;
  notchWidth: number;
  notchHeight: number;
  notchOffset: number;
  layout: BarLayout;
  wingLimit?: number;
  narrow: boolean;
  widgets: BarWidgetSetting[];
  preset?: StoredPreset;
  windowSides?: BarWindowSides;
  /** How this bar draws its preset; missing for the notch sleeve and old layouts. */
  shape?: BarShape;
}

export interface BarShape {
  side: "top" | "bottom" | "left" | "right";
  length: "floating" | "full" | "islands" | "fit";
  thickness: number;
  margin: number;
  radius: number;
  align: "start" | "centre" | "end";
  finish: "plain" | "segments" | "curved";
  start: string[];
  centre: string[];
  end: string[];
}

export interface BarWindowSides {
  left: number;
  right: number;
}

export interface BarWorkspace {
  name: string;
  displayId: string | null;
  focused: boolean;
  showing: boolean;
  windows: number;
  position?: number;
}

export interface BarWorkspaces {
  managing: boolean;
  rows: BarWorkspace[];
}

export interface BarFrontApp {
  pid: number;
  name: string;
  bundleId: string | null;
  icon: string | null;
}

export type BenchMode = "activate" | "switch" | "restore";

export type BenchState = "running" | "cancelling" | "finished" | "cancelled";

export type BenchItemKind = "app" | "command" | "url" | "folder" | "other";

export interface BenchProgress {
  id: number;
  sequence: number;
  profileId: string;
  profileName: string;
  color?: number | null;
  glyph?: string | null;
  mode: BenchMode;
  state: BenchState;
  settled: number;
  total: number;
  failed: number;
  unplaced: number;
  unavailable: number;
  layoutIssue: boolean;
  currentLabel?: string | null;
  currentKind?: BenchItemKind | null;
  currentIcon?: string | null;
  landingDesk?: string | null;
  detail?: string | null;
  durationMs: number;
}

export interface BarState {
  revision: number;
  /** The system the bar runs on. */
  platform?: Platform;
  display: BarDisplay;
  workspaces: BarWorkspaces;
  frontApp: BarFrontApp | null;
  panel: BarPanel | null;
  wing?: WingPresentation;
  bench?: BenchProgress | null;
}

export interface WingPresentation {
  id: number;
  appeared: boolean;
}

export type BarPanelId = "overview" | "cpu" | "memory" | "aiUsage" | "battery" | "volume" | "clock";

export interface BarPanel {
  id: BarPanelId;
  session: number;
  width: number;
  height: number;
  inset: number;
  lastStart: number;
  overview: BarOverview | null;
}

export interface BarOverview {
  displays: BarOverviewDisplay[];
}

export interface BarOverviewDisplay {
  id: string | null;
  name: string;
  workspaces: BarOverviewWorkspace[];
}

export interface BarOverviewWorkspace {
  name: string;
  showing: boolean;
  windows: number;
  chord: string | null;
  tiles: BarOverviewTile[];
  layout?: WorkspaceLayout;
  zoneLayoutName?: string | null;
  layoutOverride?: boolean;
}

export interface BarOverviewTile {
  id: number;
  app: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

export function barSetWorkspaceLayout(workspace: string, layout: WorkspaceLayout | null): Promise<void> {
  return invoke("bar_set_workspace_layout", { workspace, layout });
}

export function barSwitchWorkspace(workspace: string): Promise<void> {
  return invoke("bar_switch_workspace", { workspace });
}

export function barPanelOpen(id: BarPanelId, hover = false): Promise<void> {
  return invoke("bar_panel_open", hover ? { id, hover } : { id });
}

export const BAR_POINTER_LEFT_EVENT = "bar://pointer-left";

export function barPanelClose(): Promise<void> {
  return invoke("bar_panel_close");
}

export function barPanelFit(session: number, height: number): Promise<void> {
  return invoke("bar_panel_fit", { session, height });
}

/** Tells the bar window where the panel card sits, so Windows can let clicks beside it through. */
export function barPanelPlace(session: number, start: number): Promise<void> {
  return invoke("bar_panel_place", { session, start });
}

/** Tells the Workspace tab's window where the tab is drawn, so Windows lets clicks beside it through. */
export function barTabPlace(left: number, width: number, height: number): Promise<void> {
  return invoke("bar_tab_place", { left, width, height });
}

/** Pins the panel the pointer opened, after a click on its widget. */
export function barPanelPin(): Promise<void> {
  return invoke("bar_panel_pin");
}

export const BAR_STATE_EVENT = "bar://state-changed";

export const BAR_WING_FOLD_EVENT = "bar://wing-fold";

export function barWingUpdate(presentation: number, width?: number): Promise<void> {
  return invoke("bar_wing_update", { presentation, width });
}

export function barBenchExpand(expanded: boolean): Promise<void> {
  return invoke("bar_bench_expand", { expanded });
}

export function barNoticeExpand(expanded: boolean): Promise<void> {
  return invoke("bar_notice_expand", { expanded });
}

export const BAR_LAYOUT_EVENT = "bar://layout-changed";

export type LayoutNoticeStyle = "drop" | "bar" | "all";

export interface LayoutNotice {
  previous: WorkspaceLayout;
  layout: WorkspaceLayout;
  zoneLayoutName: string | null;
  style: LayoutNoticeStyle;
  stayMs: number;
}

export interface LayoutNoticeSettings {
  enabled: boolean;
  style: LayoutNoticeStyle;
  stayMs: number;
}

export function barPointerPosition(): Promise<[x: number, y: number]> {
  return invoke("bar_pointer_position");
}

export interface BarTooltip {
  x: number;
  y: number;
  width: number;
  height: number;
  text: string;
}

export function barTooltip(tooltip: BarTooltip | null): Promise<void> {
  return invoke("bar_tooltip", { tooltip });
}

export const BAR_FOCUS_EVENT = "bar://focus";

export type BarFocusStart = "first" | "last" | "layout";

export const BAR_PARKED_EVENT = "bar://parked";

export const BAR_RESIGNED_EVENT = "bar://resigned";

export function barRelease(): Promise<void> {
  return invoke("bar_release");
}

export function barFocusPass(forward: boolean): Promise<boolean> {
  return invoke("bar_focus_pass", { forward });
}

export function barState(): Promise<BarState> {
  return invoke("bar_state");
}

export function barClose(): Promise<void> {
  return invoke("bar_close");
}

export const BAR_OPEN_WORKSPACES_EVENT = "bar://open-workspaces";

export function barOpenWorkspaces(): Promise<void> {
  return invoke("bar_open_workspaces");
}

export const BAR_OPEN_BENCHES_EVENT = "bar://open-benches";

export function barOpenBenches(profileId?: string): Promise<void> {
  return invoke("bar_open_benches", profileId ? { profileId } : {});
}

export const BAR_OPEN_PAGE_EVENT = "bar://open-bar-page";

export function barOpenPage(): Promise<void> {
  return invoke("bar_open_page");
}

export interface BarSettingsStatus {
  enabled: boolean;
  menuBarAutoHide: boolean;
  displays: BarDisplayStatus[];
  /** Displays that aren't connected but still have saved bar settings. */
  kept?: string[];
  /** Those displays with their names and chosen presets, for Used before. */
  keptDisplays?: { id: string; name: string; preset?: string; builtIn?: boolean; kind?: string }[];
  preset?: string;
  presets?: BarPresetEntry[];
  layoutNotice?: LayoutNoticeSettings;
  /** Every bar preset: the built-in ones, then the files in presets/. */
  barPresets?: BarPresetSummary[];
  /** Files in presets/ that Nimble skipped, with why. */
  presetProblems?: PresetProblem[];
  /** The preset each kind of display uses unless it chooses one. */
  rules?: BarPresetRules;
  /** Each capsule's shared settings, which presets can override. */
  shared?: Record<string, Record<string, unknown>>;
  /** The preset a Duplicate or New preset request just made. */
  created?: string;
}

export interface BarPresetRules {
  notched: string;
  builtin: string;
  external: string;
  ultrawide: string;
}

export interface BarPresetSummary {
  id: string;
  name: string;
  builtIn: boolean;
  /** Every capsule the preset's bars show. */
  capsules?: string[];
  /** The capsules whose shared settings this preset overrides. */
  overridden?: string[];
  /** The values of those overrides, by capsule. */
  overrides?: Record<string, Record<string, unknown>>;
  /** Each bar: where it sits and the capsules in its zones. */
  bars?: PresetBar[];
  /** The preset's glass, type and motion. */
  style?: Partial<StoredPreset>;
}

export type BarEdge = "top" | "bottom" | "left" | "right" | "outer";
export type BarLength = "floating" | "full" | "islands" | "fit";

export interface PresetBar {
  edge: BarEdge;
  length: BarLength;
  thickness?: number;
  gap?: number;
  margin?: number;
  radius?: number;
  align?: "start" | "centre" | "end";
  finish?: "plain" | "segments" | "curved";
  fallback?: "left" | "right";
  mainDisplayReadings?: boolean;
  start?: string[];
  centre?: string[];
  end?: string[];
}

export interface PresetProblem {
  file: string;
  message: string;
}

export interface BarPresetEntry {
  name: string;
  readOnly: boolean;
  values: StoredPreset;
}

export interface BarPresetChange {
  select?: string;
  save?: { name: string; values: StoredPreset };
  rename?: { from: string; to: string };
  delete?: string;
}

export interface BarDisplayStatus {
  id: string;
  name: string;
  notched: boolean;
  layout: BarLayout | "auto";
  widgets: BarWidgetSetting[];
  /** The bar preset chosen for this display; missing while it follows its rule. */
  preset?: string;
  /** The bar preset the display's bar shows now. */
  showing?: string;
  /** Presets this display used before, most recent first. */
  used?: string[];
  /** Where the display sits on the desktop, in points with y growing downwards. */
  area?: { x: number; y: number; width: number; height: number };
  /** The camera notch's width in points, when the display has one. */
  notchWidth?: number;
  /** Why the bar shows another preset than the one chosen, if so. */
  fallback?: string;
  /** The main display, where readings show when a preset keeps them there. */
  main?: boolean;
  /** The display rule that applies here. */
  kind?: "notched" | "builtin" | "external" | "ultrawide";
  /** Where each of its bars sits, in order: Outer side resolves to left or right. */
  sides?: string[];
}

export interface BarSettingsRequest {
  enabled?: boolean;
  openMenuBarSettings?: boolean;
  /** `preset: ""` makes the display follow its rule again. */
  display?: { id: string; layout?: BarLayout | "auto"; widgets?: BarWidgetSetting[]; preset?: string };
  preset?: BarPresetChange;
  layoutNotice?: LayoutNoticeSettings;
  /** Deletes one display's bar settings. */
  forget?: string;
  rules?: BarPresetRules;
  /** Duplicates, renames or deletes a preset file. Built-in presets are read-only. */
  presetFile?: { action: "duplicate"; id: string; name?: string } | { action: "rename"; id: string; name: string } | { action: "delete"; id: string }
    | { action: "resetCapsule"; id: string; capsule?: string; field?: string }
    | { action: "setCapsule"; id: string; capsule: string; settings: Record<string, unknown> }
    | { action: "setBars"; id: string; bars: PresetBar[] }
    | { action: "setStyle"; id: string; style: StoredPreset };
  /** Merges into one capsule's shared settings; `settings: null` clears them. */
  shared?: { capsule: string; settings: Record<string, unknown> | null };
}

export function barSettings(request: BarSettingsRequest = {}): Promise<BarSettingsStatus> {
  return invoke("bar_settings", { ...request });
}
