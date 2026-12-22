import { invoke } from "@tauri-apps/api/core";

export interface AppInfo {
  name: string;
  version: string;
}

export function setMainWindowStandalone(standalone: boolean): Promise<void> {
  return invoke("set_main_window_standalone", { standalone });
}

export function appInfo(): Promise<AppInfo> {
  return invoke<AppInfo>("app_info");
}
