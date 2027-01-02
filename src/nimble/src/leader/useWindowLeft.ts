import { useEffect, useRef } from "react";
import { leader } from "./api";

const ASK_AGAIN = 100;

const stillActive = () => leader({ kind: "stillActive" }).catch(() => false);

export function useWindowLeft(active: boolean, hyperHidesFocus: boolean, onLeft: () => void) {
  const left = useRef(onLeft);
  useEffect(() => { left.current = onLeft; });
  useEffect(() => {
    if (!active) return;
    let blurred = 0;
    let timer: number | undefined;
    const back = () => {
      blurred += 1;
      window.clearTimeout(timer);
    };
    const ask = async (since: number) => {
      const here = await stillActive();
      if (since !== blurred) return;
      if (here) timer = window.setTimeout(() => void ask(since), ASK_AGAIN);
      else left.current();
    };
    const blur = () => {
      back();
      if (hyperHidesFocus) void ask(blurred);
      else left.current();
    };
    window.addEventListener("blur", blur);
    window.addEventListener("focus", back);
    return () => {
      back();
      window.removeEventListener("blur", blur);
      window.removeEventListener("focus", back);
    };
  }, [active, hyperHidesFocus]);
}
