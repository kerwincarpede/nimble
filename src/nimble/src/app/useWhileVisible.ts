import { useEffect } from "react";

export function useWhileVisible(check: () => void, everyMs: number, enabled = true) {
  useEffect(() => {
    if (!enabled) return;
    let timer: number | undefined;
    const stop = () => {
      window.clearInterval(timer);
      timer = undefined;
    };
    const start = () => {
      timer ??= window.setInterval(check, everyMs);
    };
    const follow = () => {
      if (document.visibilityState === "hidden") {
        stop();
      } else if (timer === undefined) {
        check();
        start();
      }
    };
    if (document.visibilityState !== "hidden") start();
    document.addEventListener("visibilitychange", follow);
    return () => {
      stop();
      document.removeEventListener("visibilitychange", follow);
    };
  }, [check, everyMs, enabled]);
}
