import { useEffect } from "react";
import { liveWorkspaces } from "../live-workspaces/api";
import { tileLater, tilesLater } from "./dismissed";

const TRY_EVERY_MS = 2000;

export function useTileLater() {
  useEffect(() => {
    let busy = false;
    const start = async () => {
      if (busy || !tilesLater()) return;
      busy = true;
      try {
        const status = await liveWorkspaces({ kind: "status" });
        if (!tilesLater()) return;
        if (status.enabled || status.ownership === "manager") tileLater(false);
        else if (status.permission !== false && status.ownership === "disabled") {
          await liveWorkspaces({ kind: "manage", action: "enable" });
          tileLater(false);
        }
      } catch {
        return;
      } finally {
        busy = false;
      }
    };
    void start();
    const timer = window.setInterval(() => void start(), TRY_EVERY_MS);
    return () => window.clearInterval(timer);
  }, []);
}
