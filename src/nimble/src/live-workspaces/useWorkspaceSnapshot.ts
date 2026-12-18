import { useCallback, useEffect, useRef, useState } from "react";
import { useConfigReload } from "../runtime/usePageEvent";
import { liveWorkspaces, type WorkspaceSnapshot } from "./api";
import { rememberWorkspaceIds } from "./keyBindings";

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
    const timer = window.setInterval(() => {
      const current = generation.current;
      void liveWorkspaces({ kind: "status" }).then((status) => {
        if (current === generation.current) setSnapshot((old) => old && { ...old, status });
      }).catch(() => {});
    }, 1500);
    return () => {
      generation.current += 1;
      window.clearInterval(timer);
    };
  }, [enabled, load]);
  useConfigReload(() => void load(), { focus: true, enabled });
  return { snapshot, loading, error, accept, reload: load };
}
