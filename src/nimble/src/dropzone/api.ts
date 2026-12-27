import { invoke } from "@tauri-apps/api/core";

export const DROPZONE_STATE_EVENT = "dropzone://state";

interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface ZonePreview {
  layout: string;
  workspace: string | null;
  switchesLayout: boolean;
  zones: { rect: Rect; number: number; occupants: number }[];
  selected: number | null;
}

export interface DropZoneState {
  label?: string;
  rect: Rect | null;
  swap: boolean;
  radius?: number;
  zones?: ZonePreview;
  solid?: boolean;
}

export function dropzoneState(label: string) {
  return invoke<DropZoneState>("dropzone_state", { label });
}
