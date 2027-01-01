import { invoke } from "@tauri-apps/api/core";
import type { RunOutcome } from "../runtime/types";
import type { Activation as WorkspaceActivation } from "../workspace/api";
import type { MenuLook, MenuSettings } from "./menuSettings";
import type { SnippetSelector } from "./snippetFilter";
import type { HyperConfig, HyperStatus, LeaderConfig, LeaderStatus, LoadedConfig, MenuItem } from "./types";

export type LeaderRequest =
  | { kind: "status" }
  | { kind: "load" }
  | { kind: "validate"; items: MenuItem[] }
  | { kind: "saveConfig"; config: LeaderConfig; basedOn: string }
  | { kind: "recordTrigger"; enabled: boolean }
  | { kind: "stillActive" }
  | ({ kind: "setHyper" } & HyperConfig)
  | { kind: "menuSettings" }
  | { kind: "menuLook" }
  | { kind: "setMenuSettings"; settings: MenuSettings }
  | { kind: "run"; leaderId: string; keys: string[]; revision?: string; capture?: number; leaveMs: number }
  /** A Bench's key was pressed at this time; its run follows once the menu has left. */
  | { kind: "handOff"; leaderId: string; keys: string[]; revision?: string; at: number }
  | { kind: "snippets" }
  | { kind: "pasteSnippet"; name: string; capture?: number; leaveMs: number }
  | { kind: "newSnippet"; name: string; capture?: number }
  | { kind: "open"; leaderId: string }
  | { kind: "dismiss"; capture?: number; leaveMs: number }
  | { kind: "reveal" }
  | { kind: "activate" };

export interface LeaderResults {
  status: LeaderStatus;
  load: LoadedConfig;
  validate: null;
  saveConfig: { revision: string };
  recordTrigger: null;
  stillActive: boolean;
  setHyper: HyperStatus;
  menuSettings: MenuSettings;
  menuLook: MenuLook | null;
  setMenuSettings: MenuSettings;
  run: RunOutcome | WorkspaceActivation;
  handOff: null;
  snippets: SnippetSelector;
  pasteSnippet: null;
  newSnippet: null;
  open: null;
  dismiss: null;
  reveal: null;
  activate: null;
}

export const ACTIVATE_EVENT = "leader://activate";

export const TRIGGER_STATUS_EVENT = "leader://trigger-status";

export const CAPS_LOCK_EVENT = "leader://caps-lock";

export const MENU_SETTINGS_EVENT = "leader://menu-settings";

export const MENU_LOOK_EVENT = "leader://menu-look";

export const NATIVE_INPUT_EVENT = "leader://native-input";

export const ERROR_EVENT = "leader://error";

export function leader<K extends LeaderRequest["kind"]>(
  request: Extract<LeaderRequest, { kind: K }>,
): Promise<LeaderResults[K]> {
  return invoke<LeaderResults[K]>("leader_request", { request });
}
