import { useEffect, useRef, useState } from "react";
import { usePageEvent } from "../runtime/usePageEvent";
import { ACTIVATION_EVENT, workspace } from "./api";

export function useLanded(): number {
  const [landed, setLanded] = useState(0);
  const open = useRef(true);
  useEffect(() => {
    open.current = true;
    return () => {
      open.current = false;
    };
  }, []);
  usePageEvent(ACTIVATION_EVENT, () => {
    workspace({ kind: "activation" })
      .then((run) => {
        if (open.current && run?.state === "finished") setLanded((count) => count + 1);
      })
      .catch(() => {});
  });
  return landed;
}
