import { useEffect, useState } from "react";
import { usePageEvent } from "../runtime/usePageEvent";
import { ACTIVATION_EVENT, workspace, type Activation, type WorkspaceSnapshot } from "./api";

export function useActivation() {
  const [activation, setActivation] = useState<Activation | null>(null);
  const [busy, setBusy] = useState(false);
  const [requestError, setRequestError] = useState<{ profileId?: string; message: string; latestRun?: number | null } | null>(null);
  const [statusError, setStatusError] = useState<string | null>(null);
  const [announced, setAnnounced] = useState(0);
  const running = activation?.state === "running" || activation?.state === "cancelling";

  usePageEvent(ACTIVATION_EVENT, () => setAnnounced((count) => count + 1));

  useEffect(() => {
    if (busy) return;
    let current = true;
    let timer: ReturnType<typeof setTimeout>;
    const refresh = async () => {
      let again = running;
      try {
        const next = await workspace({ kind: "activation" });
        if (!current) return;
        setActivation(next);
        setStatusError(null);
        const latestRun = next?.id ?? null;
        setRequestError((refused) => {
          if (!refused || refused.latestRun === latestRun) return refused;
          return refused.latestRun === undefined ? { ...refused, latestRun } : null;
        });
        again = next?.state === "running" || next?.state === "cancelling";
      } catch (reason) {
        if (!current) return;
        setStatusError(String(reason));
      }
      if (again) timer = setTimeout(() => void refresh(), 250);
    };
    void refresh();
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [busy, running, announced]);

  const send = async (request: Parameters<typeof workspace<"activate" | "switch" | "restore" | "cancel">>[0]) => {
    setBusy(true);
    setRequestError(null);
    try {
      setActivation(await workspace(request));
    } catch (reason) {
      setRequestError({ profileId: "profileId" in request ? request.profileId : activation?.profileId, message: String(reason) });
    } finally {
      setBusy(false);
    }
  };

  return {
    activation,
    active: busy || running,
    busy,
    errorFor: (profileId: string) => (requestError?.profileId === profileId ? requestError.message : statusError),
    activate: (profileId: string, snapshot: WorkspaceSnapshot) =>
      send({
        kind: "activate",
        profileId,
        folder: snapshot.folder,
        basedOn: snapshot.revision,
      }),
    switchBench: (profileId: string, snapshot: WorkspaceSnapshot) =>
      send({
        kind: "switch",
        profileId,
        folder: snapshot.folder,
        basedOn: snapshot.revision,
      }),
    restore: (profileId: string, snapshot: WorkspaceSnapshot) =>
      send({
        kind: "restore",
        profileId,
        folder: snapshot.folder,
        basedOn: snapshot.revision,
      }),
    cancel: (id: number) => send({ kind: "cancel", id }),
  };
}
