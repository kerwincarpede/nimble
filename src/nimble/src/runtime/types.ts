export type Platform = "windows" | "macos" | "linux";

export interface BarSupport {
  showsBar: boolean;
  reservesSpace: boolean;
  notch?: boolean;
  menuBar?: boolean;
  unavailable?: string;
}

export const PLATFORMS: Platform[] = ["macos", "windows", "linux"];

export const PLATFORM_NAMES: Record<Platform, string> = {
  macos: "macOS",
  windows: "Windows",
  linux: "Linux",
};

export type AppId =
  | { kind: "bundleId"; id: string }
  | { kind: "exe"; path: string }
  | { kind: "aumid"; id: string }
  | { kind: "desktopId"; id: string };

export interface EnvVar {
  name: string;
  value: string;
}

export type CommandMode = { mode: "argv"; program: string; args: string[] } | { mode: "shell"; script: string };

export type CommandSpec = CommandMode & {
  cwd: string | null;
  env: EnvVar[];
  timeoutMs: number;
  maxOutputBytes: number;
};

export type Target =
  | { type: "unavailable" }
  | { type: "app"; app: AppId; folder?: string | null; args?: string[] }
  | { type: "folder"; path: string }
  | { type: "url"; url: string }
  | { type: "urls"; urls: string[] }
  | { type: "command"; command: CommandSpec };

export type PlatformTargets = Record<Platform, Target>;

export interface Action {
  id: string;
  label: string;
  targets: PlatformTargets;
}

export interface ConfigDocument {
  version: number;
  namespaces: Record<string, unknown>;
}

export interface ConfigSnapshot {
  folder: string;
  revision: string;
  document: ConfigDocument;
  recoveredFrom: string | null;
  benchError?: string;
  upgradeError?: string;
}

export type RunOutcome =
  | { status: "handedOff" }
  | { status: "exited"; code: number | null; stdout: string; stderr: string; truncated: boolean }
  | { status: "timedOut"; output: string };

export interface BackgroundStatus {
  tray: boolean;
  loginItemBlocked: boolean;
}

export type PermissionState = "allowed" | "needed" | "notNeeded";

export interface Permissions {
  accessibility: PermissionState;
  inputMonitoring: PermissionState;
}

export type PermissionName = keyof Permissions;

export const APP_ID_KINDS: Record<Platform, AppId["kind"][]> = {
  macos: ["bundleId"],
  windows: ["exe", "aumid"],
  linux: ["desktopId"],
};

export function unavailableTargets(): PlatformTargets {
  return { windows: { type: "unavailable" }, macos: { type: "unavailable" }, linux: { type: "unavailable" } };
}

export function blankTarget(type: Target["type"], platform: Platform): Target {
  switch (type) {
    case "unavailable":
      return { type };
    case "app": {
      const kind = APP_ID_KINDS[platform][0];
      return { type, app: kind === "exe" ? { kind, path: "" } : { kind, id: "" } };
    }
    case "folder":
      return { type, path: "" };
    case "url":
      return { type, url: "" };
    case "urls":
      return { type, urls: ["", ""] };
    case "command":
      return {
        type,
        command: { mode: "argv", program: "", args: [], cwd: null, env: [], timeoutMs: 60000, maxOutputBytes: 65536 },
      };
  }
}

export const MAX_URLS = 50;

export function linksTarget(urls: string[]): Target {
  return urls.length === 1 ? { type: "url", url: urls[0] } : { type: "urls", urls };
}

export function linksOf(target: Extract<Target, { type: "url" | "urls" }>): string[] {
  return target.type === "url" ? [target.url] : target.urls;
}

function savedUrl(url: string): boolean {
  return /^[A-Za-z][A-Za-z0-9+.-]*:\S+$/.test(url);
}

export function validUrl(url: string): boolean {
  if (!savedUrl(url)) return false;
  const hostWithPort = /^(localhost|[^:]*\.[^:]*):\d+([/?#]|$)/i.test(url);
  return !hostWithPort && !/^https?:\/*$/i.test(url);
}

export function targetProblem(target: Target, platform: Platform, unchanged = false): string | null {
  const valid = unchanged ? savedUrl : validUrl;
  switch (target.type) {
    case "unavailable":
      return null;
    case "app": {
      if (!APP_ID_KINDS[platform].includes(target.app.kind)) return "That kind of app ID does not work here.";
      const value = target.app.kind === "exe" ? target.app.path : target.app.id;
      if (!value.trim()) return "Choose an app, or enter its ID.";
      if (typeof target.folder === "string" && !target.folder.trim()) return "Choose a folder.";
      return null;
    }
    case "folder":
      return target.path.trim() ? null : "Choose a folder.";
    case "url":
      return valid(target.url) ? null : "Enter a full address, such as https://example.com";
    case "urls":
      if (target.urls.length < 2) return "Add at least two websites.";
      if (target.urls.length > MAX_URLS) return `Open at most ${MAX_URLS} websites with one action.`;
      return target.urls.every(valid) ? null : "Enter a full address for every website, such as https://example.com";
    case "command": {
      const c = target.command;
      const empty = c.mode === "argv" ? !c.program.trim() : !c.script.trim();
      if (empty) return "Enter a command to run.";
      if (c.timeoutMs < 1 || c.timeoutMs > 3600000) return "Stop the command within an hour.";
      if (c.maxOutputBytes < 0 || c.maxOutputBytes > 1048576) return "Keep at most 1024 KB of output.";
      if (c.env.some((v) => !v.name || v.name.includes("="))) return "Environment names cannot be empty or contain =.";
      return null;
    }
  }
}

export function newShellCommand(script = ""): CommandSpec {
  return { mode: "shell", script, cwd: null, env: [], timeoutMs: 60000, maxOutputBytes: 65536 };
}

export function addressProblem(url: string): string | null {
  return validUrl(url.trim()) ? null : "Enter a full address, such as https://example.com";
}

export function unquoted(text: string, platform: Platform): string {
  return platform === "windows" ? text.replace(/^\s*"([^"]+)"\s*$/, "$1") : text;
}

export function takesFolder(app: AppId): boolean {
  return app.kind !== "aumid";
}

export function takesArgs(app: AppId): boolean {
  return app.kind === "bundleId" || app.kind === "exe";
}

export function changeApp(target: Target, app: AppId): Target {
  const before = target.type === "app" ? target : null;
  return {
    type: "app",
    app,
    ...(before?.folder && takesFolder(app) ? { folder: before.folder } : {}),
    ...(before?.args?.length && takesArgs(app) ? { args: before.args } : {}),
  };
}

export function sameArgs(left: string[] | undefined, right: string[] | undefined): boolean {
  return JSON.stringify(left ?? []) === JSON.stringify(right ?? []);
}

export interface TypedKey {
  types: string[];
  name: string | null;
}

export interface KeyLayout {
  labels: Partial<Record<string, string>>;
  missing: string[];
  modifierTypes: boolean;
  question: string | null;
  gnome: boolean;
  places: Partial<Record<string, number>>;
  recorded: Partial<Record<string, string | null>>;
  cutPlaces?: Partial<Record<string, string>>;
  characters?: Partial<Record<string, [string, string]>>;
  typed?: Partial<Record<string, TypedKey[]>>;
}
