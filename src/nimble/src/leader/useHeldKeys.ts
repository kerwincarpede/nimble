import { useCallback, useEffect, useRef } from "react";
import type { Platform } from "../runtime/types";

type Press = { code: string; key: string; repeat: boolean };

const idOf = (event: Pick<Press, "code" | "key">) => event.code || event.key;

export function useHeldKeys(platform: Platform): (event: Press) => boolean {
  const down = useRef(new Set<string>());
  useEffect(() => {
    const keys = down.current;
    const release = (event: KeyboardEvent) => keys.delete(idOf(event));
    const forget = () => keys.clear();
    window.addEventListener("keyup", release, true);
    window.addEventListener("blur", forget);
    return () => {
      window.removeEventListener("keyup", release, true);
      window.removeEventListener("blur", forget);
    };
  }, []);
  return useCallback((event) => {
    if (platform !== "linux") return event.repeat;
    const held = down.current.has(idOf(event));
    down.current.add(idOf(event));
    return held;
  }, [platform]);
}
