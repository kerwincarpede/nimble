import { emit } from "@tauri-apps/api/event";
import type { Leader } from "../leader/types";
import type { NamedWorkspace, WorkspaceEdit, WorkspaceSnapshot } from "../live-workspaces/api";
import type { TilingSettings } from "../live-workspaces/tiling";
import type { ZoneCommit } from "../live-workspaces/zones/commit";
import type { ZoneSettings } from "../live-workspaces/zones/presets";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import type { Platform } from "../runtime/types";
import type { Profile } from "../workspace/api";
import { applyBarRequest, barStatus, mapDisplays, ownerSetup, type FakeBarSettings } from "./mockBarSettings";
import { mockCommands } from "./mockCommands";
import { applyWorkspaceEdit } from "./mockWorkspaceConfig";

const FOLDER = "/home/me/.config/nimble";
const CHANGED_OUTSIDE = "The configuration changed outside Nimble. Reload it before saving.";

interface Saved {
  leaders: Leader[];
  benches: Profile[];
  workspaces: NamedWorkspace[];
  tiling: TilingSettings;
  textScale: number;
  bar: FakeBarSettings;
}

type File = "leaders" | "benches" | "tiling" | "settings";

function zoneSettings(previous: ZoneSettings | undefined, next: ZoneSettings): ZoneSettings {
  const kept = Object.entries({ ...previous, layout: next.layout, zoneLayout: next.zoneLayout }).filter(([, value]) => value !== undefined);
  return Object.fromEntries(kept);
}

function saveZones({ workspaces, tiling }: Pick<Saved, "workspaces" | "tiling">, { layouts, levels }: ZoneCommit): Pick<Saved, "workspaces" | "tiling"> {
  const zoneLayouts = (tiling.zoneLayouts ?? []).filter(({ id }) => !layouts.some((change) => change.id === id));
  let next: TilingSettings = { ...tiling, zoneLayouts: [...zoneLayouts, ...layouts.flatMap(({ value }) => value ?? [])] };
  let rows = workspaces;
  for (const { workspace, display, settings } of levels) {
    if (workspace) rows = rows.map((row) => {
      if (row.name !== workspace) return row;
      if (!display) return { ...row, layout: settings.layout ?? null, zoneLayout: settings.zoneLayout ?? null };
      const others = Object.fromEntries(Object.entries(row.displayLayouts ?? {}).filter(([id]) => id !== display));
      return { ...row, displayLayouts: settings.layout || settings.zoneLayout ? { ...others, [display]: settings } : others };
    });
    else if (!display) next = zoneSettings(next, settings) as TilingSettings;
    else {
      const rule = { id: display, ...zoneSettings(next.displays?.find(({ id }) => id === display), settings) };
      const others = (next.displays ?? []).filter(({ id }) => id !== display);
      next = { ...next, displays: Object.keys(rule).length > 1 ? [...others, rule] : others };
    }
  }
  return { workspaces: rows, tiling: next };
}

function filesOf(edit: WorkspaceEdit): File[] {
  if (edit.kind === "rename") return ["tiling", "benches", "settings"];
  if (edit.kind === "remove") return ["tiling", "benches", "settings", "leaders"];
  if (edit.kind === "displays" || edit.kind === "onlyWhenConnected" || edit.kind === "create") return ["tiling", "settings"];
  return ["tiling"];
}

/** Fakes the whole window's backend over one set of files, and refuses a save based on an old copy of the files it writes, as Nimble does. */
export function mockWindow({ platform = "macos", view = "live-workspaces", ...start }: Partial<Saved> & { platform?: Platform; view?: string } = {}) {
  localStorage.setItem("nimble.setupDismissed", "1");
  localStorage.setItem("nimble.view", view);
  let saved: Saved = { leaders: [], benches: [], workspaces: [], tiling: {}, textScale: 110, bar: ownerSetup(), ...start };
  const versions: Record<File, number> = { leaders: 1, benches: 1, tiling: 1, settings: 1 };
  const revision = () => Object.entries(versions).map(([file, version]) => `${file}=${version}`).join(";");
  const check = (basedOn: string, files: File[]) => {
    if (files.some((file) => !basedOn.split(";").includes(`${file}=${versions[file]}`))) throw CHANGED_OUTSIDE;
  };
  const write = (next: Partial<Saved>, ...files: File[]) => {
    saved = { ...saved, ...next };
    for (const file of files) versions[file] += 1;
    const change = { revision: revision(), file: files.length === 1 ? files[0] : undefined };
    setTimeout(() => void emit(CONFIG_CHANGED_EVENT, change).catch(() => {}), 0);
  };
  const displays = mapDisplays(saved.bar);
  const snapshot = (): WorkspaceSnapshot => ({
    folder: FOLDER, revision: revision(), upgraded: false, upgradeError: null, problem: null, notice: null, overlay: "",
    benches: saved.benches.map(({ name }) => name), workspaces: saved.workspaces, tiling: saved.tiling,
    leaderKeys: saved.leaders.filter(({ trigger }) => trigger.key).map(({ name, trigger }) => ({ name, key: trigger.key })),
    status: {
      ownership: "manager", enabled: true, permission: true, displays,
      capabilities: { management: true, layout: true, drag: true, animation: true, automation: true },
    },
  });
  const benches = () => ({ folder: FOLDER, revision: revision(), recoveredFrom: null, config: { profiles: saved.benches }, profileErrors: {} });
  mockCommands({
    statistics: () => ({ confirmed: true, share: false, doNotTrack: false, sends: false }),
    set_main_window_standalone: () => null,
    app_info: () => ({ name: "Nimble", version: "1.0.0" }),
    text_scale: () => saved.textScale,
    step_text_scale: ({ step }) => {
      write({ textScale: step === "reset" ? 110 : saved.textScale + (step === "bigger" ? 5 : -5) }, "settings");
      return saved.textScale;
    },
    theme: () => "system",
    fake_update: () => null,
    check_update: () => null,
    update_channel: () => "stable",
    highlight_request: () => ({ backend: platform === "linux" ? "x11" : platform, compositor: null, composited: true, autoRadius: 10 }),
    bar_settings: (request) => {
      if (Object.keys(request ?? {}).length) write({ bar: applyBarRequest(saved.bar, request) }, "settings");
      return barStatus(saved.bar);
    },
    snippets_request: () => ({ snippets: [], recoveredFrom: null }),
    runtime_request: ({ request }) => {
      switch (request.kind) {
        case "platform": return platform;
        case "revision": return revision();
        case "setting": return null;
        case "saveNamespace":
          check(request.basedOn, request.checkLeaderRevision ? ["tiling", "leaders"] : ["tiling"]);
          write({ tiling: request.value as TilingSettings }, "tiling");
          return { revision: revision() };
        default: throw new Error(`Unexpected runtime ${request.kind}`);
      }
    },
    live_workspace_request: ({ request }) => {
      switch (request.kind) {
        case "load": return snapshot();
        case "status": return snapshot().status;
        case "manage": return snapshot();
        case "recordKeys": return null;
        case "edit": {
          const { edit } = request;
          check(request.basedOn, filesOf(edit));
          if (edit.kind === "zones") write(saveZones(saved, edit.update), "tiling");
          else {
            const { workspaces, tiling } = applyWorkspaceEdit(snapshot(), edit);
            write({ workspaces, tiling: tiling ?? {} }, ...filesOf(edit));
          }
          return snapshot();
        }
        default: throw new Error(`Unexpected Workspace request ${request.kind}`);
      }
    },
    workspace_request: ({ request }) => {
      switch (request.kind) {
        case "status": return { profiles: saved.benches.length > 0 };
        case "load": return benches();
        case "save":
          check(request.basedOn, ["benches"]);
          write({ benches: request.config.profiles }, "benches");
          return benches();
        case "displays": return { platform, displays, unavailable: null, wayland: false };
        case "deskNames": return saved.workspaces.map(({ name }) => name);
        case "deskColors": return {} as Record<string, string>;
        case "checkApps": return request.apps.map(() => true);
        case "excludedApps": return request.apps.map(() => false);
        case "openWindows": return { available: false, reason: "Not here", displays: [], windows: [] };
        case "activation": return null;
        case "appRules": return { folder: FOLDER, revision: revision(), problem: null, float: [], exclude: [], builtInExclusions: [], returnReopenedApps: true, unlisted: 0, pendingReleases: [], problems: [] };
        default: throw new Error(`Unexpected Bench request ${request.kind}`);
      }
    },
    leader_request: ({ request }) => {
      switch (request.kind) {
        case "load": return { config: { leaders: saved.leaders }, revision: revision(), recoveredFrom: null };
        case "status": return { error: null, suggestions: [], nativeInput: true, portal: { state: "notUsed" } };
        case "recordTrigger": return null;
        case "saveConfig":
          check(request.basedOn, ["leaders"]);
          write({ leaders: request.config.leaders }, "leaders");
          return { revision: revision() };
        default: throw new Error(`Unexpected leader ${request.kind}`);
      }
    },
  });
  return {
    saved: () => saved,
    /** Changes the files as an import, a hand edit or another window would. */
    changeOutside: (change: Partial<Saved>) => write(change, "leaders", "benches", "tiling", "settings"),
  };
}
