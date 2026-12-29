import type { Channel, InvokeArgs } from "@tauri-apps/api/core";
import { watchListeners } from "./emitTo";
import { mockIPC } from "@tauri-apps/api/mocks";
import type { AppInfo } from "../app/api";
import type { TextSizeStep } from "../app/textSize";
import type { Theme } from "../app/theme";
import type { GnomeExtensionState } from "../app/gnomeExtension";
import type { InstallProgress, UpdateChannel, UpdateInfo } from "../app/updates";
import type { BluetoothReading } from "../bar/bluetooth/api";
import type { NetworkReading } from "../bar/network/api";
import type { TeamsReading } from "../bar/teams/api";
import type { GithubAccount, GithubAdded, GithubReading } from "../bar/github/api";
import type { BarPanelId, BarSettingsRequest, BarSettingsStatus, BarState, BarTooltip, BarTooltipSide } from "../bar/api";
import type { AiConnected, AiUsage } from "../bar/ai-usage/api";
import type { DeviceBatteryHealth, DeviceBatterySample, DeviceOutputChoice, DeviceReading } from "../bar/device/api";
import type { SystemReading } from "../bar/system/api";
import type { DropZoneState } from "../dropzone/api";
import type { HighlightRequest, HighlightResults } from "../focus/api";
import type { LeaderRequest, LeaderResults } from "../leader/api";
import type { ZoneOverlayInput, ZoneOverlayResult, ZoneOverlayState } from "../live-workspaces/zones/api";
import type { LiveWorkspaceRequest, LiveWorkspaceResults } from "../live-workspaces/api";
import type { RuntimeRequest, RuntimeResults } from "../runtime/api";
import type { SnippetRequest, SnippetResults } from "../snippets/api";
import type { StatisticsRoute, StatisticsStatus } from "../statistics/api";
import type { WorkspaceRequest, WorkspaceResults } from "../workspace/api";

type RequestCommand<Req extends { kind: string }, Res extends Record<Req["kind"], unknown>> = (args: {
  request: Req;
}) => Res[Req["kind"]];

type Commands = {
  app_info: () => AppInfo;
  bar_state: () => BarState;
  bar_bench_expand: (args: { expanded: boolean }) => null;
  bar_notice_place: (args: { card: [number, number, number, number] }) => null;
  bar_notice_expand: (args: { expanded: boolean }) => null;
  bar_bring_window: (args: { id: number }) => null;
  bar_tooltips: (args: { tooltips: BarTooltip[]; side: BarTooltipSide }) => null;
  bar_pointer_position: () => [x: number, y: number];
  bar_glass_update: (args: { rects: { x: number; y: number; width: number; height: number; radius: number }[] }) => null;
  bar_settings: (args: BarSettingsRequest) => BarSettingsStatus;
  bar_open_workspaces: () => null;
  bar_open_benches: (args?: { profileId?: string }) => null;
  bar_open_page: () => null;
  bar_panel_open: (args: { id: BarPanelId; hover?: boolean }) => null;
  bar_panel_close: () => null;
  bar_set_workspace_layout: (args: { workspace: string; layout: "tiles" | "accordion" | "scrolling" | "zones" | null }) => null;
  bar_switch_workspace: (args: { workspace: string }) => null;
  bar_panel_fit: (args: { session: number; height: number; phase?: "grow" | "settled"; seq?: number }) => null;
  bar_island_draw: (args: { session: number; seq: number; rects: [number, number, number, number][] }) => null;
  bar_panel_closed: (args: { session: number }) => null;
  bar_panel_place: (args: { session: number; start: number }) => null;
  bar_panel_pin: () => null;
  bar_parts_place: (args: { parts: [number, number][] }) => null;
  bar_release: () => null;
  bar_focus_pass: (args: { forward: boolean }) => boolean;
  system_reading: () => SystemReading;
  open_activity_monitor: () => null;
  ai_usage: () => AiUsage;
  ai_usage_refresh: () => null;
  ai_usage_sign_in: (args: { account: string }) => AiConnected;
  ai_usage_sign_in_cancel: (args: { account: string }) => null;
  ai_usage_profile: (args: { profile: string }) => AiConnected;
  ai_usage_reconnected: (args: { account: string }) => null;
  device_reading: () => DeviceReading;
  set_display_awake: (args: { enabled: boolean }) => null;
  set_volume: (args: { outputId: number; percent: number }) => DeviceReading;
  set_muted: (args: { outputId: number; muted: boolean }) => DeviceReading;
  audio_outputs: () => DeviceOutputChoice[];
  set_audio_output: (args: { outputId: number }) => null;
  battery_health: () => DeviceBatteryHealth | null;
  battery_history: () => DeviceBatterySample[];
  bluetooth_reading: () => BluetoothReading;
  open_bluetooth_settings: () => null;
  set_bluetooth_connected: (args: { id: string; connected: boolean }) => null;
  set_bluetooth_on: (args: { on: boolean }) => null;
  network_reading: () => NetworkReading;
  open_network_settings: () => null;
  show_network_name: () => null;
  set_wifi_on: (args: { on: boolean }) => null;
  teams_reading: () => TeamsReading;
  open_teams: () => null;
  github_reading: () => GithubReading;
  github_refresh: () => null;
  github_check_repository: (args: { repository: string }) => GithubAdded;
  open_github: (args: { url: string }) => null;
  github_account: () => GithubAccount;
  text_scale: () => number;
  set_text_scale: (args: { scale: number }) => number;
  step_text_scale: (args: { step: TextSizeStep }) => number;
  theme: () => Theme;
  reduced_motion: () => boolean | null;
  set_theme: (args: { theme: Theme }) => Theme;
  manage_nimble: () => boolean;
  set_manage_nimble: (args: { enabled: boolean }) => boolean;
  set_main_window_standalone: (args: { standalone: boolean }) => null;
  gnome_extension: () => GnomeExtensionState;
  gnome_extension_install: () => GnomeExtensionState;
  gnome_extension_remove: () => GnomeExtensionState;
  fake_update: () => UpdateInfo | null;
  check_update: () => UpdateInfo | null;
  install_update: (args: { onProgress: Channel<InstallProgress> }) => null;
  statistics: () => StatisticsStatus;
  statistics_preview: (args: { route: StatisticsRoute | null }) => string;
  set_share_statistics: (args: { share: boolean }) => null;
  confirm_statistics: (args: { route: StatisticsRoute | null }) => null;
  update_channel: () => UpdateChannel;
  set_update_channel: (args: { channel: UpdateChannel }) => null;
  "plugin:process|restart": () => null;
  live_workspace_request: RequestCommand<LiveWorkspaceRequest, LiveWorkspaceResults>;
  runtime_request: RequestCommand<RuntimeRequest, RuntimeResults>;
  leader_request: RequestCommand<LeaderRequest, LeaderResults>;
  snippets_request: RequestCommand<SnippetRequest, SnippetResults>;
  workspace_request: RequestCommand<WorkspaceRequest, WorkspaceResults>;
  highlight_request: RequestCommand<HighlightRequest, HighlightResults>;
  zone_overlay_open: (args: { input: ZoneOverlayInput; onFinish: Channel<ZoneOverlayResult> }) => null;
  zone_overlay_state: () => ZoneOverlayState;
  zone_overlay_finish: (args: { result: ZoneOverlayResult }) => null;
  zone_overlay_cancel: () => null;
  dropzone_state: (args: { label: string }) => DropZoneState;
  "plugin:event|listen": () => number;
  "plugin:event|unlisten": () => null;
};

export type CommandName = keyof Commands;

export type CommandResult<C extends CommandName> = Awaited<ReturnType<Commands[C]>>;

export type CommandHandlers = {
  [C in CommandName]?: (args: Parameters<Commands[C]>[0]) => CommandResult<C> | Promise<CommandResult<C>>;
};

export type CommandCall = { cmd: string; payload?: InvokeArgs };

export function mockCommands(handlers: CommandHandlers): CommandCall[] {
  const calls: CommandCall[] = [];
  const byName = new Map<string, (args: unknown) => unknown>(
    Object.entries(handlers) as [string, (args: unknown) => unknown][],
  );
  mockIPC((cmd, payload) => {
    calls.push({ cmd, payload });
    const handler = byName.get(cmd);
    if (handler) return handler(payload);
    throw new Error(`No mock for the "${cmd}" command`);
  }, { shouldMockEvents: true });
  watchListeners();
  return calls;
}
