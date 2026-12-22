import { useCallback, useEffect, useRef, useState } from "react";
import { keepUnchanged } from "../app/keepUnchanged";
import { useWhileVisible } from "../app/useWhileVisible";
import { useConfigReload } from "../runtime/usePageEvent";
import { liveWorkspaces, type WorkspaceSnapshot } from "./api";
import { rememberWorkspaceIds } from "./keyBindings";

const STATUS_EVERY_MS = 1500;

export function useWorkspaceSnapshot(enabled = true) {
  const [snapshot, setSnapshot] = useState<WorkspaceSnapshot | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const generation = useRef(0);
  const accept = (next: WorkspaceSnapshot) => {
    generation.current += 1;
    rememberWorkspaceIds(next.workspaces);
    setSnapshot(next);
    setError(null);
    setLoading(false);
  };
  const load = useCallback(async () => {
    const current = ++generation.current;
    try {
      const next = await liveWorkspaces({ kind: "load" });
      if (current === generation.current) {
        rememberWorkspaceIds(next.workspaces);
        setSnapshot(next);
        setError(null);
      }
    } catch (error) {
      if (current === generation.current) setError(String(error));
    } finally {
      if (current === generation.current) setLoading(false);
    }
  }, []);
  useEffect(() => {
    if (!enabled) return;
    const reload = () => void load();
    reload();
    return () => {
      generation.current += 1;
    };
  }, [enabled, load]);
  const checkStatus = useCallback(() => {
    const current = generation.current;
    void liveWorkspaces({ kind: "status" }).then((status) => {
      if (current !== generation.current) return;
      setSnapshot((old) => old && keepUnchanged(old, { ...old, status }));
    }).catch(() => {});
  }, []);
  useWhileVisible(checkStatus, STATUS_EVERY_MS, enabled);
  useConfigReload(() => void load(), { focus: true, enabled });
  return { snapshot, loading, error, accept, reload: load };
}
