import { useCallback, useEffect, useState } from "react";
import { useConfigReload, useLatestReply } from "../runtime/usePageEvent";
import { setupRoute } from "../onboarding/dismissed";
import { confirmStatistics, setShareStatistics, statistics, statisticsPreview, type StatisticsStatus } from "./api";

export interface Statistics {
  status: StatisticsStatus | null;
  preview: string | null;
  loaded: boolean;
  busy: boolean;
  problem: string | null;
  share: (on: boolean) => Promise<void>;
  confirm: () => Promise<boolean>;
  reload: () => Promise<void>;
}

const message = (reason: unknown) => String(reason).replace(/^Error: /, "");

export function useStatistics({ asking = false } = {}): Statistics {
  const [status, setStatus] = useState<StatisticsStatus | null>(null);
  const [preview, setPreview] = useState<string | null>(null);
  const [loaded, setLoaded] = useState(false);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const { ask } = useLatestReply();

  const reload = useCallback(async () => {
    const newest = ask();
    const [next, json] = await Promise.all([
      statistics().catch(() => null),
      statisticsPreview(asking ? setupRoute() : null).catch(() => null),
    ]);
    if (!newest()) return;
    setStatus(next);
    setPreview(json);
    setLoaded(true);
  }, [ask, asking]);
  useEffect(() => {
    void Promise.resolve().then(reload);
  }, [reload]);
  useConfigReload(() => void reload(), { focus: true });

  const run = async (work: () => Promise<void>) => {
    setBusy(true);
    setProblem(null);
    try {
      await work();
      return true;
    } catch (reason) {
      setProblem(message(reason));
      return false;
    } finally {
      await reload();
      setBusy(false);
    }
  };

  return {
    status, preview, loaded, busy, problem,
    share: async (on) => { await run(() => setShareStatistics(on)); },
    confirm: () => run(() => confirmStatistics(setupRoute())),
    reload,
  };
}
