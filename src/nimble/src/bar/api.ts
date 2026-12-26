import type { WorkspaceLayout } from "../live-workspaces/api";
import { invoke } from "@tauri-apps/api/core";
import type { StoredPreset } from "./preset";
import type { WorkspaceMode } from "../leader/types";
import type { Platform } from "../runtime/types";

export type BarLayout = "capsules" | "full" | "rail-left" | "rail-right" | "notch-tab" | "bottom";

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
  narrow: boolean;
  widgets: BarWidgetSetting[];
  preset?: StoredPreset;
  windowSides?: BarWindowSides;
  shape?: BarShape;
  /** The resolved preset ID. */
  barPreset?: string;
  fallback?: string;
  /** The bar draws a notch at the top of a display without one; the notch sizes describe it. */
  drawnNotch?: boolean;
  moreBars?: boolean;
  /** The number widgets whose % numbers are hidden; missing while every one shows them. */
  hiddenPercentages?: CapsuleId[];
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
  /** At a camera, the capsules next to it, which the bar draws either side. */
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
  showing: boolean;
  windows: number;
  label?: string;
}

export interface BarWorkspaces {
  managing: boolean;
  rows: BarWorkspace[];
}

export interface BarFrontApp {
  pid: number;
  name: string;
  bundleId: string | null;
  icon?: string | null;
}

export type BenchState = "running" | "cancelling" | "finished" | "cancelled";

export type BenchItemKind = "app" | "command" | "url" | "folder" | "other";

export interface BenchProgress {
  id: number;
  sequence: number;
  profileId: string;
  profileName: string;
  color?: number | null;
  glyph?: string | null;
  mode: WorkspaceMode;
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
  detailItem?: string | null;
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
  bench?: BenchProgress | null;
}

export type BarPanelId = "overview" | "cpu" | "memory" | "aiUsage" | "battery" | "volume" | "clock" | "network" | "bluetooth" | "teams" | "github";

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
  label?: string;
  chord: string | null;
  layout?: WorkspaceLayout;
  zoneLayoutName?: string | null;
  layoutOverride?: boolean;
}

export function barSetWorkspaceLayout(workspace: string, layout: WorkspaceLayout | null): Promise<void> {
  return invoke("bar_set_workspace_layout", { workspace, layout });
}

/** Brings a window a rule sent elsewhere to the Workspace you are on. */
export function barBringWindow(id: number): Promise<void> {
  return invoke("bar_bring_window", { id });
}

export function barSwitchWorkspace(workspace: string): Promise<void> {
  return invoke("bar_switch_workspace", { workspace });
}

export function barPanelOpen(id: BarPanelId, hover = false): Promise<void> {
  return invoke("bar_panel_open", hover ? { id, hover } : { id });
}

export const BAR_POINTER_LEFT_EVENT = "bar://pointer-left";
export const BAR_POINTER_EVENT = "bar://pointer";
export const BAR_WHEEL_EVENT = "bar://wheel";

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

/** Tells the bar window which parts of a top or bottom bar are drawn, each `[left, right]` in points, so a click beside a pill or between islands reaches the window beneath. An empty list gives the whole row back. */
export function barPartsPlace(parts: [number, number][]): Promise<void> {
  return invoke("bar_parts_place", { parts });
}

/** Pins the panel the pointer opened, after a click on its widget. */
export function barPanelPin(): Promise<void> {
  return invoke("bar_panel_pin");
}

export const BAR_STATE_EVENT = "bar://state-changed";

/** A Bench whose key was just pressed, or null when its run could not start. */
export interface CaughtBench extends Pick<BenchProgress, "profileId" | "color" | "glyph"> {
  /** When the key was pressed, as `Date.now()`. */
  at: number;
}

export const BAR_BENCH_CAUGHT_EVENT = "bar://bench-caught";

export function barBenchExpand(expanded: boolean): Promise<void> {
  return invoke("bar_bench_expand", { expanded });
}

export function barNoticeExpand(expanded: boolean): Promise<void> {
  return invoke("bar_notice_expand", { expanded });
}

export function barNoticePlace(card: [left: number, top: number, right: number, bottom: number]): Promise<void> {
  return invoke("bar_notice_place", { card });
}

export const BAR_LAYOUT_EVENT = "bar://layout-changed";

export type LayoutNoticeStyle = "drop" | "bar" | "all";

/** A new window a rule sent to a Workspace that isn't showing. */
export interface SentWindow {
  window: number;
  app: string;
  workspace: string;
}

export interface LayoutNotice {
  previous: WorkspaceLayout;
  layout: WorkspaceLayout;
  zoneLayoutName: string | null;
  cycle: WorkspaceLayout[];
  style: LayoutNoticeStyle;
  stayMs: number;
  /** Set when the notice names where a window went instead of a layout. */
  sent?: SentWindow;
  /** Set when an undo or redo names the step it took, such as "Undid Move left". */
  step?: string;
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

export type BarTooltipSide = "top" | "bottom" | "left" | "right";

export function barTooltips(tooltips: BarTooltip[], side: BarTooltipSide): Promise<void> {
  return invoke("bar_tooltips", { tooltips, side });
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

export const BAR_OPEN_WORKSPACES_EVENT = "bar://open-workspaces";

export function barOpenWorkspaces(): Promise<void> {
  return invoke("bar_open_workspaces");
}

export const BAR_OPEN_BENCHES_EVENT = "bar://open-benches";

export function barOpenBenches(profileId?: string): Promise<void> {
  return invoke("bar_open_benches", profileId ? { profileId } : {});
}

export const BAR_OPEN_PAGE_EVENT = "bar://open-bar-page";

export function barOpenPage(configure?: "github"): Promise<void> {
  return invoke("bar_open_page", configure ? { configure } : {});
}

export type BarPosition = "top" | "bottom" | "left" | "right" | "outer";
export type BarSide = "top" | "bottom" | "left" | "right";
export type CapsuleId = "frontApp" | "workspaces" | "cpu" | "memory" | "ai" | "network" | "bluetooth" | "teams" | "github" | "battery" | "volume" | "clock";
export type CapsuleZone = "start" | "centre" | "end";
export type DisplayKind = "notched" | "builtin" | "external" | "ultrawide";

export type PaletteChoices = Record<string, string>;

export interface PaletteChange {
  theme: string;
  name: string;
}

export type NotchChoice = "automatic" | "notch" | "none";

export interface FocusStyle {
  mark: "frame" | "aura";
  color: string;
  blend: number;
  width: number;
  opacity: number;
  roundness: "auto" | number;
  placement: "outside" | "inside" | "center";
  motion: "jump" | "glide";
}

export type FocusOverrides = Partial<FocusStyle>;

export interface ThemeFocus {
  defaults: FocusStyle;
  overrides: FocusOverrides;
  accent: { dark: string; light: string };
}

export interface FocusChange {
  theme: string;
  overrides: FocusOverrides;
}

export type WidgetLists = Record<string, Partial<Record<CapsuleId, boolean>>>;

export interface BarSettingsStatus {
  theme: string;
  palettes: PaletteChoices;
  focus: Record<string, ThemeFocus>;
  enabled: boolean;
  menuBarAutoHide: boolean;
  /** Nimble hid the menu bar, so it can offer to show it again. */
  menuBarHiddenByNimble: boolean;
  layoutNotice: LayoutNoticeSettings;
  /** Whether each number widget shows its % number, for every display. */
  widgetPercentages: Partial<Record<CapsuleId, boolean>>;
  /** Whether each display's own widget list has each widget on. A display with no list follows its theme. */
  widgetLists: WidgetLists;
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
  zones: CapsuleZone[];
}

export interface BarPreview {
  /** x, y, width and height in points from the display's top-left, y down. */
  frame: [number, number, number, number];
  display: BarDisplay;
}

export interface BarDisplayUsing {
  position: BarPosition;
  side: BarSide;
}

export interface WhatShows {
  id: CapsuleId;
  enabled: boolean;
  /** Where it sits now. */
  zone: CapsuleZone;
  saved?: CapsuleZone;
  /** Where it may sit under this preset on this display: always the start and the end. */
  zones?: CapsuleZone[];
  /** The one display it shows on; while that display is unplugged, it shows on the main display. */
  onlyOn?: WidgetOnlyOn;
}

export interface WidgetOnlyOn {
  /** As saved: the display's name, or its ID when another connected display shares the name. */
  value: string;
  name: string;
  /** The connected display it shows on, absent while that display is unplugged. */
  id?: string;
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
  using: BarDisplayUsing;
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
  notch: NotchChoice;
  atNotch: boolean;
  aroundNotch: CapsuleId[];
}

export interface BarDisplayRequest {
  id: string;
  position?: BarPosition;
  /** The whole list in order; a capsule without a zone keeps the theme's own place. */
  widgets?: { id: CapsuleId; enabled: boolean; zone?: CapsuleZone }[];
  /** Clears the list, so the theme's own capsules apply. */
  resetWidgets?: boolean;
  notch?: NotchChoice;
  /** Keeps a widget to one display (a connected display's ID), or null for every display. */
  widgetDisplay?: { widget: CapsuleId; display: string | null; lists?: WidgetLists };
}

export interface BarSettingsRequest {
  theme?: string;
  palette?: PaletteChange;
  focus?: FocusChange;
  enabled?: boolean;
  openMenuBarSettings?: boolean;
  /** Hides the macOS menu bar, or puts back the setting from before Nimble hid it. */
  hideMenuBar?: boolean;
  layoutNotice?: LayoutNoticeSettings;
  /** Shows or hides one number widget's % number on every display. */
  widgetPercentages?: { widget: CapsuleId; shown: boolean };
  /** Deletes a disconnected display's saved bar settings. */
  forget?: string;
  display?: BarDisplayRequest;
  /** Opens the presets folder, creating it first. */
  revealPresetsFolder?: boolean;
}

export function barSettings(request: BarSettingsRequest = {}): Promise<BarSettingsStatus> {
  return invoke("bar_settings", { ...request });
}
