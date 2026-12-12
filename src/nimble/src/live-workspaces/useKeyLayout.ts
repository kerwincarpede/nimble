import { useEffect, useState } from "react";
import { rememberKeyLabels } from "../app/keys";
import { runtime } from "../runtime/api";
import type { KeyLayout } from "../runtime/types";
import { NO_LAYOUT } from "./keyStyles";

export function useKeyLayout(): KeyLayout {
  return useReadKeyLayout() ?? NO_LAYOUT;
}

export function useReadKeyLayout(): KeyLayout | null {
  const [layout, setLayout] = useState<KeyLayout | null>(null);
  useEffect(() => {
    let gone = false;
    const read = () => runtime({ kind: "keyLayout" }).then((next) => {
      if (gone) return;
      rememberKeyLabels(next.labels);
      setLayout((old) => (JSON.stringify(old) === JSON.stringify(next) ? old : next));
    }).catch(() => { if (!gone) setLayout((old) => old ?? NO_LAYOUT); });
    void read();
    window.addEventListener("focus", read);
    return () => {
      gone = true;
      window.removeEventListener("focus", read);
    };
  }, []);
  return layout;
}
