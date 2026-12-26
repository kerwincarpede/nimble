import { createContext, useCallback, useContext, useEffect, useRef, useState } from "react";
import { useConfigReload, useLatestReply } from "../runtime/usePageEvent";
import { workspace, type Profile, type WorkspaceConfig, type WorkspaceSnapshot } from "./api";
import { profileProblem } from "./profile";

export type ProfilesChange = (profiles: Profile[]) => Profile[];

export type SaveState =
  | { state: "saved" }
  | { state: "saving" }
  | { state: "waiting"; problem: string; bench?: { id: string; name: string } }
  | { state: "failed"; message: string };

export interface Workspaces {
  snapshot: WorkspaceSnapshot | null;
  profiles: Profile[];
  error: string | null;
  save: SaveState;
  change: (change: ProfilesChange, options?: { quiet?: boolean }) => void;
  reload: () => Promise<WorkspaceSnapshot | null>;
  retry: () => void;
  discard: () => Promise<void>;
  hiddenRun: number | null;
  hideRun: (id: number | null) => void;
}

const QUIET_MS = 450;

export function useWorkspaceStore(): Workspaces {
  const [snapshot, setSnapshot] = useState<WorkspaceSnapshot | null>(null);
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [save, setSave] = useState<SaveState>({ state: "saved" });
  const [hiddenRun, hideRun] = useState<number | null>(null);
  const failed = useRef(false);
  useEffect(() => {
    failed.current = save.state === "failed";
  }, [save]);
  const latest = useRef<WorkspaceSnapshot | null>(null);
  const shown = useRef<Profile[]>([]);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const busy = useRef(false);
  const again = useRef(false);
  const flushAgain = useRef<() => void>(() => {});
  const replies = useLatestReply();

  const adopt = useCallback((next: WorkspaceSnapshot) => {
    latest.current = next;
    shown.current = next.config.profiles;
    setSnapshot(next);
    setProfiles(next.config.profiles);
    setError(null);
  }, []);

  const reload = useCallback(async () => {
    const current = replies.ask();
    try {
      const next = await workspace({ kind: "load" });
      if (!current()) return next;
      const clean = shown.current === latest.current?.config.profiles;
      const readable = !next.recoveredFrom;
      if (!busy.current && !timer.current && (clean || !latest.current)) {
        adopt(next);
        if (readable) setSave((current) => (current.state === "failed" ? { state: "saved" } : current));
      } else if (latest.current && next.folder === latest.current.folder && JSON.stringify(next.config.profiles) === JSON.stringify(latest.current.config.profiles)) {
        const base = latest.current;
        latest.current = { ...next, config: base.config };
        setSnapshot(latest.current);
        if (readable && failed.current && (base.recoveredFrom || next.revision !== base.revision)) flushAgain.current();
      }
      return next;
    } catch (reason) {
      if (current() && !latest.current) setError(String(reason));
      return null;
    }
  }, [adopt, replies]);

  const flush = useCallback(async () => {
    timer.current = undefined;
    if (busy.current) {
      again.current = true;
      return;
    }
    const base = latest.current;
    if (!base) return;
    const next = shown.current;
    if (next === base.config.profiles) {
      setSave({ state: "saved" });
      return;
    }
    const unchanged = new Set(base.config.profiles.map((profile) => JSON.stringify(profile)));
    for (const profile of next) {
      const problem = unchanged.has(JSON.stringify(profile)) ? null : profileProblem(profile);
      if (!problem) continue;
      const name = profile.name.trim() || base.config.profiles.find(({ id }) => id === profile.id)?.name || "Another Bench";
      setSave({ state: "waiting", problem, bench: { id: profile.id, name } });
      return;
    }
    busy.current = true;
    setSave({ state: "saving" });
    const config: WorkspaceConfig = { profiles: next };
    try {
      const saved = await workspace({ kind: "save", config, folder: base.folder, basedOn: base.revision });
      replies.settle();
      latest.current = saved;
      setSnapshot(saved);
      if (shown.current === next) {
        shown.current = saved.config.profiles;
        setProfiles(saved.config.profiles);
        if (!timer.current && !again.current) setSave({ state: "saved" });
      }
    } catch (reason) {
      const fresh = await workspace({ kind: "load" }).catch(() => null);
      if (fresh && fresh.folder === base.folder && JSON.stringify(fresh.config.profiles) === JSON.stringify(base.config.profiles)) {
        replies.settle();
        latest.current = { ...fresh, config: base.config };
        setSnapshot(latest.current);
      }
      if (!timer.current && !again.current) setSave({ state: "failed", message: String(reason) });
    } finally {
      busy.current = false;
    }
    if (again.current) {
      again.current = false;
      if (!timer.current) flushAgain.current();
    }
  }, [replies]);

  useEffect(() => {
    flushAgain.current = () => void flush();
  }, [flush]);

  const change = useCallback(
    (apply: ProfilesChange, options: { quiet?: boolean } = {}) => {
      const next = apply(shown.current);
      shown.current = next;
      setProfiles(next);
      clearTimeout(timer.current);
      if (options.quiet) {
        timer.current = setTimeout(() => void flush(), QUIET_MS);
        setSave({ state: "saving" });
      } else {
        timer.current = undefined;
        if (busy.current) setSave({ state: "saving" });
        void flush();
      }
    },
    [flush],
  );

  useEffect(() => {
    void Promise.resolve().then(reload);
    return () => clearTimeout(timer.current);
  }, [reload]);
  useConfigReload((change) => {
    if (!change || change.revision !== latest.current?.revision) void reload();
  }, { focus: true });

  const discard = async () => {
    if (busy.current || timer.current) return;
    const before = shown.current;
    try {
      const fresh = await workspace({ kind: "load" });
      if (shown.current !== before || busy.current || timer.current) return;
      replies.settle();
      adopt(fresh);
      setSave({ state: "saved" });
    } catch (reason) {
      setSave({ state: "failed", message: String(reason) });
    }
  };

  return { snapshot, profiles, error, save, change, reload, retry: () => { if (!timer.current && !busy.current) void flush(); }, discard, hiddenRun, hideRun };
}

export const WorkspacesContext = createContext<Workspaces>({
  snapshot: null,
  profiles: [],
  error: null,
  save: { state: "saved" },
  change: () => {},
  reload: async () => null,
  retry: () => {},
  discard: async () => {},
  hiddenRun: null,
  hideRun: () => {},
});

export function workspacesSettled(save: SaveState): boolean {
  return save.state === "saved" || save.state === "failed";
}

export function useWorkspaces(): Workspaces {
  return useContext(WorkspacesContext);
}
