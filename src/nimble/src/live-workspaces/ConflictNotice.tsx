import { useEffect } from "react";
import { useToast } from "../app/toast";
import { liveWorkspaces } from "./api";
import { conflictNotice } from "./managementState";

export default function ConflictNotice({ show }: { show: () => void }) {
  const toast = useToast();
  useEffect(() => {
    let gone = false;
    void liveWorkspaces({ kind: "status" }).then((status) => {
      if (!gone && status.conflict) toast(conflictNotice(status.conflict), "warn", { label: "Show", run: show });
    }).catch(() => {});
    return () => {
      gone = true;
    };
  }, [show, toast]);
  return null;
}
