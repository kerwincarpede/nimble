import { useCallback, useLayoutEffect, useRef } from "react";
import type { Platform } from "../runtime/types";

const idOf = ({ code, key }: KeyboardEvent) => code || key;

export function useHeldKeys(platform: Platform): (event: Pick<KeyboardEvent, "repeat">) => boolean {
  const alreadyDown = useRef(false);
  useLayoutEffect(() => {
    if (platform !== "linux") return;
    const down = new Set<string>();
    const press = (event: KeyboardEvent) => {
      alreadyDown.current = down.has(idOf(event));
      down.add(idOf(event));
    };
    const release = (event: KeyboardEvent) => down.delete(idOf(event));
    const forget = () => down.clear();
    window.addEventListener("keydown", press, true);
    window.addEventListener("keyup", release, true);
    window.addEventListener("blur", forget);
    return () => {
      window.removeEventListener("keydown", press, true);
      window.removeEventListener("keyup", release, true);
      window.removeEventListener("blur", forget);
    };
  }, [platform]);
  return useCallback((event) => platform === "linux" ? alreadyDown.current : event.repeat, [platform]);
}
