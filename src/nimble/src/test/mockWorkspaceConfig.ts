import type { NamedWorkspace, WorkspaceEdit, WorkspaceSnapshot as LiveSnapshot } from "../live-workspaces/api";
import type { WorkspaceSnapshot as BenchSnapshot } from "../workspace/api";
import type { CommandHandlers } from "./mockCommands";

const folder = "/home/me/.config/nimble";

const emptyBenches: BenchSnapshot = {
  folder, revision: "w1", recoveredFrom: null, config: { profiles: [] }, profileErrors: {},
};

const emptyWorkspaces: LiveSnapshot = {
  folder, revision: "r1", upgraded: false, upgradeError: null, problem: null, notice: null,
  benches: [], workspaces: [], overlay: "", tiling: null, leaderKeys: [],
  status: { ownership: "unsupported", displays: [] },
};

type BenchCommands = NonNullable<CommandHandlers["workspace_request"]>;
type WorkspaceCommands = NonNullable<CommandHandlers["live_workspace_request"]>;

interface Scenario {
  benches?: BenchSnapshot;
  workspaces?: LiveSnapshot;
  onEdit?: (edit: WorkspaceEdit) => void;
}

export function mockWorkspaceConfig({
  benches: initialBenches = emptyBenches,
  workspaces: initialWorkspaces = emptyWorkspaces,
  onEdit,
}: Scenario = {}) {
  let benches = initialBenches;
  let workspaces = initialBenches.config.profiles.length
    ? { ...initialWorkspaces, benches: initialBenches.config.profiles.map(({ name }) => name) }
    : initialWorkspaces;
  let benchRevision = 0;
  let workspaceRevision = 0;
  const held: Array<(release: () => void) => void> = [];
  return {
    benches: (fallback: BenchCommands): BenchCommands => (args) => {
      const { request } = args;
      switch (request.kind) {
        case "status":
          return { profiles: benches.config.profiles.length > 0 };
        case "load": {
          const read = benches;
          const hold = held.shift();
          if (!hold) return read;
          return new Promise<BenchSnapshot>((resolve) => hold(() => resolve(read)));
        }
        case "save":
          checkWrite(request, benches);
          benches = { ...benches, config: request.config, revision: `${initialBenches.revision}:${++benchRevision}` };
          workspaces = { ...workspaces, benches: benches.config.profiles.map(({ name }) => name) };
          return benches;
        default:
          return fallback(args);
      }
    },
    workspaces: (({ request }) => {
      switch (request.kind) {
        case "load":
          return workspaces;
        case "status":
          return workspaces.status;
        case "edit":
          checkWrite(request, workspaces);
          onEdit?.(request.edit);
          workspaces = { ...applyWorkspaceEdit(workspaces, request.edit), revision: `${initialWorkspaces.revision}:${++workspaceRevision}` };
          return workspaces;
        case "manage":
          workspaces = { ...workspaces, status: { ...workspaces.status, ownership: "manager", enabled: true, paused: request.action === "pause" } };
          return workspaces;
        case "runHook":
          return { at: 1, ok: true, code: 0, message: null };
        case "recordKeys":
          return null;
      }
    }) satisfies WorkspaceCommands,
    /** Holds the next Bench load: it reads the file now and replies when released. */
    holdBenchLoad: () => new Promise<() => void>((ready) => { held.push(ready); }),
    /** Changes the Bench file outside the page, or points it at another folder. */
    changeBenches: (next: Partial<BenchSnapshot>) => { benches = { ...benches, ...next }; },
    saveTiling: (tiling: LiveSnapshot["tiling"]) => {
      workspaces = { ...workspaces, tiling, revision: `${initialWorkspaces.revision}:${++workspaceRevision}` };
      return { revision: workspaces.revision };
    },
    replaceWorkspaces: (rows: NamedWorkspace[]) => { workspaces = { ...workspaces, workspaces: rows }; },
  };
}

function checkWrite(
  { folder, basedOn }: { folder: string; basedOn: string },
  snapshot: { folder: string; revision: string },
) {
  if (folder !== snapshot.folder) throw new Error("The configuration folder changed. Reload before saving.");
  if (basedOn !== snapshot.revision) throw new Error("The configuration changed outside Nimble. Reload it before saving.");
}

function withoutKeysFor(tiling: LiveSnapshot["tiling"], { id, name }: NamedWorkspace): LiveSnapshot["tiling"] {
  if (!tiling) return tiling;
  const kept = <T,>(keys: Record<string, T> = {}) => Object.fromEntries(Object.entries(keys)
    .filter(([, value]) => typeof value !== "string" || ![id, name].some((target) => target && value.endsWith(` ${target}`))));
  return {
    ...tiling,
    ...(tiling.shortcuts && { shortcuts: { ...tiling.shortcuts, direct: kept(tiling.shortcuts.direct), service: kept(tiling.shortcuts.service) } }),
    ...(tiling.gestures && { gestures: kept(tiling.gestures) }),
  };
}

function checkName(rows: NamedWorkspace[], name: string, own?: NamedWorkspace) {
  const others = rows.filter((row) => row !== own);
  if (others.some((row) => row.name.toLowerCase() === name.toLowerCase())) throw new Error("That Workspace name is already used. Names ignore case.");
  if (others.some((row) => row.id === name)) throw new Error("Another Workspace uses that as its ID. Choose a different name.");
}

export function applyWorkspaceEdit(snapshot: LiveSnapshot, edit: WorkspaceEdit): LiveSnapshot {
  if (edit.kind === "overlay") return { ...snapshot, overlay: edit.app };
  if (edit.kind === "zones") throw new Error("Use a zone-specific fixture to test zone changes");
  const rows = [...snapshot.workspaces];
  if (edit.kind === "create") {
    const { name, label, color, displays, position } = edit;
    checkName(rows, name);
    const slug = name.trim().toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-+|-+$/g, "") || "workspace";
    let id = slug;
    for (let n = 2; rows.some((other) => other.id === id); n += 1) id = `${slug}-${n}`;
    rows.splice(position, 0, { id, name, ...(label && { label }), color, displays, enter: [], leave: [], keys: [], benches: [], commands: [] });
    return { ...snapshot, workspaces: rows };
  }
  const index = rows.findIndex(({ name }) => name === edit.name);
  if (index < 0) throw new Error(`Unknown Workspace "${edit.name}"`);
  const row = rows[index];
  switch (edit.kind) {
    case "rename":
      checkName(rows, edit.target, row);
      rows[index] = { ...row, name: edit.target };
      break;
    case "remove":
      rows.splice(index, 1);
      return { ...snapshot, workspaces: rows, tiling: withoutKeysFor(snapshot.tiling, row) };
    case "reorder":
      rows.splice(index, 1);
      rows.splice(edit.position, 0, row);
      break;
    case "color":
      rows[index] = { ...row, color: edit.color };
      break;
    case "label":
      rows[index] = { ...row, label: edit.label };
      break;
    case "onlyWhenConnected":
      rows[index] = { ...row, onlyWhenConnected: edit.on };
      break;
    case "layout":
      rows[index] = { ...row, layout: edit.layout };
      break;
    case "displays":
      rows[index] = { ...row, displays: edit.displays };
      break;
    case "addAction":
      rows[index] = { ...row, [edit.trigger]: [...row[edit.trigger], edit.action] };
      break;
    case "reorderAction": {
      const actions = [...row[edit.trigger]];
      actions.splice(edit.to, 0, actions.splice(edit.from, 1)[0]);
      rows[index] = { ...row, [edit.trigger]: actions };
      break;
    }
    case "removeAction":
      rows[index] = { ...row, [edit.trigger]: row[edit.trigger].filter((_, i) => i !== edit.index) };
      break;
  }
  return { ...snapshot, workspaces: rows };
}
