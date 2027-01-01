import { useEffect, useState } from "react";
import { keepUnchanged } from "../app/keepUnchanged";
import { changeApp, sameArgs, unquoted, type AppId, type Platform, type Target } from "../runtime/types";
import { workspace, type InstalledApp, type OpenWindow } from "./api";
import { sameAppIdentity } from "./layouts";

let cached: Promise<InstalledApp[]> | null = null;

export function installedApps(): Promise<InstalledApp[]> {
  cached ??= workspace({ kind: "apps" }).catch(() => {
    cached = null;
    return [];
  });
  return cached;
}

let refreshing: Promise<InstalledApp[]> | null = null;

function refreshInstalledApps(): Promise<InstalledApp[]> {
  const before = cached;
  refreshing ??= workspace({ kind: "apps" })
    .then((apps) => {
      cached = Promise.resolve(apps);
      return apps;
    })
    .catch(() => before ?? [])
    .finally(() => { refreshing = null; });
  return refreshing;
}

export function forgetInstalledApps(): void {
  cached = null;
}

export function useInstalledApps(): InstalledApp[] | null {
  const [apps, setApps] = useState<InstalledApp[] | null>(null);
  useEffect(() => {
    let current = true;
    const show = (next: InstalledApp[]) => { if (current) setApps((before) => keepUnchanged(before, next)); };
    const refresh = () => void refreshInstalledApps().then(show);
    void installedApps().then(show);
    window.addEventListener("focus", refresh);
    return () => {
      current = false;
      window.removeEventListener("focus", refresh);
    };
  }, []);
  return apps;
}

export function appMatches({ name, fileName }: InstalledApp, query: string): boolean {
  const wanted = query.trim().toLowerCase();
  return [name, fileName].some((text) => text?.toLowerCase().includes(wanted));
}

export function hasOpenWindow(app: InstalledApp, windows: OpenWindow[]): boolean {
  return windows.some((window) => (!app.args?.length && sameAppIdentity(window.app, app.app)) || window.appName === app.name);
}

export type AppWithArgs = Pick<InstalledApp, "app" | "args">;

export function sameInstalledApp(left: AppWithArgs, right: AppWithArgs): boolean {
  return sameAppIdentity(left.app, right.app) && sameArgs(left.args, right.args);
}

export function installedFor(wanted: AppWithArgs, apps: InstalledApp[]): InstalledApp | undefined {
  return apps.find((app) => sameInstalledApp(app, wanted))
    ?? apps.find((app) => !app.args?.length && sameAppIdentity(app.app, wanted.app));
}

export function alreadyAdded(app: AppWithArgs, added: AppWithArgs[], apps: InstalledApp[]): boolean {
  return added.some((other) => sameAppIdentity(other.app, app.app)
    && (app.args?.length ? sameArgs(other.args, app.args) : !installedFor(other, apps)?.args?.length));
}

export function onePerProgram(apps: InstalledApp[]): InstalledApp[] {
  const plain = apps.filter((app) => !app.args?.length);
  const names = (app: InstalledApp) => (other: InstalledApp) => sameAppIdentity(other.app, app.app);
  return apps.filter((app) => !app.args?.length || (!plain.some(names(app)) && apps.find(names(app)) === app));
}

export function targetFor({ app, args }: AppWithArgs): Target {
  return { type: "app", app, ...(args?.length ? { args } : {}) };
}

export function pickedTarget(before: Target, picked: AppWithArgs, apps: InstalledApp[]): Target {
  const ownArgs = before.type === "app" && !installedFor(before, apps)?.args?.length;
  const next = changeApp(ownArgs || before.type !== "app" ? before : { ...before, args: undefined }, picked.app);
  return picked.args?.length ? { ...next, args: picked.args } as Target : next;
}

export function initials(name: string): string {
  const words = name.trim().split(/\s+/).filter(Boolean);
  if (words.length > 1 && /^[A-Z]/.test(words[1])) return (words[0][0] + words[1][0]).toUpperCase();
  const word = words[0] ?? "?";
  return word.slice(0, 2).replace(/^./, (first) => first.toUpperCase());
}

export function tileTone(name: string): number {
  let hash = 0;
  for (const char of name.toLowerCase()) hash = (hash * 33 + char.charCodeAt(0)) >>> 0;
  return (hash % 6) + 1;
}

export const APP_ID_HELP: Record<Platform, string> = {
  macos: "Bundle ID, such as com.figma.Desktop",
  windows: "App ID or the path to its .exe",
  linux: "Desktop entry ID, such as org.gnome.Nautilus",
};

export function manualAppId(text: string, platform: Platform): AppId {
  const value = unquoted(text, platform).trim();
  if (platform === "macos") return { kind: "bundleId", id: value };
  if (platform === "linux") return { kind: "desktopId", id: value.replace(/\.desktop$/, "") };
  return /\.exe$/i.test(value) || /[\\/]/.test(value) ? { kind: "exe", path: value } : { kind: "aumid", id: value };
}
