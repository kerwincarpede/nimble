import { Channel, invoke } from "@tauri-apps/api/core";
import type { Rect } from "../map/layout";
import type { Gaps } from "../tiling";
import type { Zone, ZoneLayout } from "./presets";

export interface ZoneOverlayInput {
  display: string;
  title: string;
  layout: ZoneLayout;
  saved: ZoneLayout[];
  edited: boolean;
  gaps: Gaps;
}

export interface ZoneOverlayState {
  input: ZoneOverlayInput;
  workArea: Rect;
  availableArea: Rect;
  windows: ZoneReferenceWindow[] | null;
}

export interface ZoneReferenceWindow {
  app: string;
  frame: Rect;
}

export type ZoneOverlayResult = { kind: "cancelled" } | { kind: "done"; layoutId: string; zones: Zone[] | null };

export function openZoneOverlay(input: ZoneOverlayInput, finish: (result: ZoneOverlayResult) => void) {
  const onFinish = new Channel<ZoneOverlayResult>(finish);
  return invoke<void>("zone_overlay_open", { input, onFinish });
}

export function zoneOverlayState() {
  return invoke<ZoneOverlayState>("zone_overlay_state");
}

export function finishZoneOverlay(result: ZoneOverlayResult) {
  return invoke<void>("zone_overlay_finish", { result });
}

export function cancelZoneOverlay() {
  return invoke<void>("zone_overlay_cancel");
}
