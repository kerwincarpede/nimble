import type { WorkspaceLayout } from "../live-workspaces/api";
import { invoke } from "@tauri-apps/api/core";
import type { StoredPreset } from "./preset";
import type { Platform } from "../runtime/types";

export type BarLayout = "capsules" | "centre-wing" | "full" | "rail-left" | "rail-right" | "notch-tab" | "bottom";

export interface BarWidgetSetting {
  id: string;
  enabled: boolean;
  /** Where the display moved this capsule; missing keeps the preset's own place. */
  zone?: CapsuleZone;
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
  /** The resolved preset ID. */
  barPreset?: string;
  fallback?: string;
  /** The bar draws a notch at the top of a display without one; the notch sizes describe it. */
  drawnNotch?: boolean;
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
  /** The direct key bound to Choose Workspace layout, if any. */
  layoutChord?: string | null;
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
export const BAR_POINTER_EVENT = "bar://pointer";

export function barPanelClose(): Promise<void> {
  return invoke("bar_panel_close");
}

export type BarFitPhase = "grow" | "settled";

export function barPanelFit(session: number, height: number, phase?: BarFitPhase, seq?: number): Promise<void> {
  return invoke("bar_panel_fit", phase ? { session, height, phase, seq } : { session, height });
}

export function barIslandDraw(session: number, seq: number, rects: [number, number, number, number][]): Promise<void> {
  return invoke("bar_island_draw", { session, seq, rects });
}

export function barPanelClosed(session: number): Promise<void> {
  return invoke("bar_panel_closed", { session });
}

/** Tells the bar window where the panel card sits, so Windows can let clicks beside it through. */
export function barPanelPlace(session: number, start: number): Promise<void> {
  return invoke("bar_panel_place", { session, start });
}

/** Tells the Workspace tab's window where the tab is drawn, so Windows lets clicks beside it through. */
export function barTabPlace(left: number, width: number, height: number): Promise<void> {
  return invoke("bar_tab_place", { left, width, height });
}

/** Tells the bar window which parts of a top or bottom bar are drawn, each `[left, right]` in points, so a click beside a pill or between islands reaches the window beneath. An empty list gives the whole row back. */
export function barPartsPlace(parts: [number, number][]): Promise<void> {
  return invoke("bar_parts_place", { parts });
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

export type BarFocusStart = "first" | "last" | "layout" | BarPanelId;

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

export type BarPosition = "top" | "bottom" | "left" | "right" | "outer";
export type BarSide = "top" | "bottom" | "left" | "right";
export type CapsuleId = "frontApp" | "workspaces" | "cpu" | "memory" | "ai" | "battery" | "volume" | "clock";
export type CapsuleZone = "start" | "centre" | "end";
export type DisplayKind = "notched" | "builtin" | "external" | "ultrawide";

export interface PaletteChoices {
  monolith: string;
  ember: string;
  halo: string;
  focus: string;
}

export interface FocusOpacities { monolith: number; ember: number; halo: number }

export interface PaletteChange {
  skin: "monolith" | "ember" | "halo";
  name: string;
}

export interface BarSettingsStatus {
  palettes?: PaletteChoices;
  /** The focus highlight's opacity for each theme on dark, defaults included. */
  focusOpacity?: FocusOpacities;
  /** The same on light, where a theme's palette may draw it stronger. */
  focusOpacityLight?: FocusOpacities;
  enabled: boolean;
  menuBarAutoHide: boolean;
  layoutNotice: LayoutNoticeSettings;
  /** This desktop places bars only at the top (GNOME). */
  topOnly: boolean;
  /** The gallery: shipped presets first, then files by file name. */
  presets: PresetSummary[];
  /** Files in presets/ that Nimble skipped, with why. */
  presetProblems: PresetProblem[];
  /** The capsules this system draws. */
  capsules: CapsuleId[];
  displays: BarDisplayStatus[];
  /** Displays that aren't connected but still have saved bar settings. */
  kept?: string[];
}

export interface PresetPlacement {
  ok: boolean;
  reason?: string;
}

export interface PresetSummary {
  id: string;
  name: string;
  /** One line under the name; empty for files. */
  blurb: string;
  source: "shipped" | "file";
  /** Offered, in the order Top, Bottom, Left, Right, Outer. */
  positions: BarPosition[];
  defaultPosition: BarPosition;
  defaultCapsules: CapsuleId[];
  placeable: Partial<Record<BarPosition, PresetPlacement>>;
  /** Files set their own position. */
  fixedPosition: boolean;
}

export interface BarPreview {
  /** x, y, width and height in points from the display's top-left, y down. */
  frame: [number, number, number, number];
  display: BarDisplay;
}

export interface BarDisplayUsing {
  preset: string;
  position: BarPosition;
  side: BarSide;
  /** False while the display follows its kind's default. */
  explicit: boolean;
}

export interface WhatShows {
  id: CapsuleId;
  enabled: boolean;
  /** Where it sits now. */
  zone: CapsuleZone;
  /** Where it may sit under this preset on this display: always the start and the end. */
  zones?: CapsuleZone[];
}

export interface PresetProblem {
  file: string;
  message: string;
}

export interface BarDisplayStatus {
  id: string;
  name: string;
  notched: boolean;
  main: boolean;
  builtIn: boolean;
  /** Width and height in points. */
  size: [number, number];
  kind: DisplayKind;
  /** The display's own choice; missing while it follows the default. */
  own?: { preset: string; position?: BarPosition };
  using: BarDisplayUsing;
  /** What "Use the default" gives. */
  defaultChoice: { preset: string; position: BarPosition };
  /** Zone by zone, in bar order within each. */
  whatShows: WhatShows[];
  whatShowsDiffers: boolean;
  /** The zones this display's preset draws, in bar order; a rail's run top to bottom. */
  zones?: CapsuleZone[];
  /** Why the bar shows something other than the choice, if so. */
  fallback?: string;
  /** The bar windows shown on this display now. */
  bars: BarPreview[];
  /** By preset ID: the bars this display would show with that preset. */
  previews: Record<string, BarPreview[]>;
  /** The bar draws a notch at the top of this display; always false where the display has a real one. */
  drawnNotch: boolean;
}

export interface BarDisplayRequest {
  id: string;
  /** A preset ID, or "" to use the default again. */
  preset?: string;
  position?: BarPosition;
  /** The whole list in order; a capsule without a zone keeps the preset's own place. */
  widgets?: { id: CapsuleId; enabled: boolean; zone?: CapsuleZone }[];
  /** Clears the list, so the preset's default capsules apply. */
  resetWidgets?: boolean;
  drawnNotch?: boolean;
}

export interface FocusOpacityChange {
  skin: "monolith" | "ember" | "halo";
  opacity: number;
}

export interface BarSettingsRequest {
  palette?: PaletteChange;
  focusOpacity?: FocusOpacityChange;
  enabled?: boolean;
  openMenuBarSettings?: boolean;
  layoutNotice?: LayoutNoticeSettings;
  /** Deletes a disconnected display's saved bar settings. */
  forget?: string;
  display?: BarDisplayRequest;
  /** A display ID: its preset and position become its kind's default, and it follows the default again. */
  setDefault?: string;
  /** Opens the presets folder, creating it first. */
  revealPresetsFolder?: boolean;
}

export function barSettings(request: BarSettingsRequest = {}): Promise<BarSettingsStatus> {
  return invoke("bar_settings", { ...request });
}
