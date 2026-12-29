import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { MAIN_SHOWN_EVENT } from "../runtime/api";

const inView = () => document.visibilityState !== "hidden";

const SIGNS_OF_USE = ["focus", "pointermove", "keydown"] as const;

export function useOpened(): boolean {
  const [opened, setOpened] = useState(inView);
  useEffect(() => {
    if (opened) return;
    const open = () => setOpened(true);
    const follow = () => { if (inView()) open(); };
    follow();
    const stop = listen(MAIN_SHOWN_EVENT, open, { target: "main" });
    document.addEventListener("visibilitychange", follow);
    for (const sign of SIGNS_OF_USE) window.addEventListener(sign, open);
    return () => {
      void stop.then((unlisten) => unlisten()).catch(() => {});
      document.removeEventListener("visibilitychange", follow);
      for (const sign of SIGNS_OF_USE) window.removeEventListener(sign, open);
    };
  }, [opened]);
  return opened;
}
