import { invoke } from "@tauri-apps/api/core";
import type { BackgroundStatus, BarSupport, ConfigSnapshot, KeyLayout, PermissionName, Permissions, Platform } from "./types";

export type RuntimeRequest =
  | { kind: "platform" }
  | { kind: "barSupport" }
  | { kind: "load" }
  | { kind: "saveNamespace"; namespace: string; value: unknown; basedOn: string; checkLeaderRevision?: boolean }
  | { kind: "revision" }
  | { kind: "chooseFolder" }
  | { kind: "import"; basedOn: string }
  | { kind: "importFolder"; basedOn: string }
  | { kind: "export" }
  | { kind: "openFile"; file: string }
  | { kind: "vscode" }
  | { kind: "openFolderInVsCode" }
  | { kind: "setting"; key: string }
  | { kind: "setSetting"; key: string; value: unknown }
  | { kind: "startAtLogin" }
  | { kind: "setStartAtLogin"; enabled: boolean }
  | { kind: "openLoginItems" }
  | { kind: "resumeWindowManagementAtLogin" }
  | { kind: "setResumeWindowManagementAtLogin"; enabled: boolean }
  | { kind: "quit" }
  | { kind: "background" }
  | { kind: "pickFolder" }
  | { kind: "revealFolder" }
  | { kind: "revealLogsFolder" }
  | { kind: "firstRun" }
  | { kind: "permissions" }
  | { kind: "openPermission"; which: PermissionName }
  | { kind: "keyLayout" }
  | { kind: "prepareRestart"; beforeSetup?: boolean }
  | { kind: "showWindow" }
  | { kind: "signOut" }
  | { kind: "keyboardHelper" }
  | { kind: "setKeyboardHelper"; on: boolean };

export type KeyboardHelper = { state: "on" } | { state: "off" } | { state: "unavailable"; reason: string };

export interface RuntimeResults {
  platform: Platform;
  barSupport: BarSupport;
  load: ConfigSnapshot;
  saveNamespace: { revision: string };
  revision: string;
  chooseFolder: ConfigSnapshot | null;
  import: ConfigSnapshot | null;
  importFolder: ConfigSnapshot | null;
  export: boolean;
  openFile: null;
  vscode: boolean;
  openFolderInVsCode: null;
  setting: unknown;
  setSetting: { revision: string };
  startAtLogin: boolean;
  setStartAtLogin: boolean;
  openLoginItems: null;
  resumeWindowManagementAtLogin: boolean;
  setResumeWindowManagementAtLogin: boolean;
  quit: null;
  background: BackgroundStatus;
  pickFolder: string | null;
  revealFolder: null;
  revealLogsFolder: null;
  firstRun: boolean;
  permissions: Permissions;
  openPermission: null;
  keyLayout: KeyLayout;
  prepareRestart: null;
  showWindow: null;
  signOut: null;
  keyboardHelper: KeyboardHelper;
  setKeyboardHelper: KeyboardHelper;
}

export const SHOW_KEYS_EVENT = "main-window://show-keys";

/** Sent by **New rule from this window** (`rule-from-window`) with the window that had focus. */
export const RULE_FROM_WINDOW_EVENT = "main-window://rule-from-window";

/** The focused window **New rule from this window** fills **Add rule** with, and the rules that placed it. */
export interface RuleSource {
  appName: string;
  title: string;
  kind: "normal" | "dialog" | "fixed-size";
  placedBy: string[];
}

export const MAIN_SHOWN_EVENT = "main-window://shown";

export const CONFIG_CHANGED_EVENT = "runtime://config-changed";

export function runtime<K extends RuntimeRequest["kind"]>(
  request: Extract<RuntimeRequest, { kind: K }>,
): Promise<RuntimeResults[K]> {
  return invoke<RuntimeResults[K]>("runtime_request", { request });
}
