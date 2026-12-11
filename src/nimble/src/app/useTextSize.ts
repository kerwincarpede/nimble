import { useCallback, useEffect, useState } from "react";
import { setTextScale, stepTextScale, textScale, TEXT_SCALE, type TextSizeStep } from "./textSize";

export interface TextSize {
  scale: number;
  set: (scale: number) => Promise<string | null>;
  step: (step: TextSizeStep) => Promise<string | null>;
}

export function useTextSize(): TextSize {
  const [scale, setScale] = useState(TEXT_SCALE.initial);
  useEffect(() => {
    textScale().then(setScale).catch(() => {});
  }, []);
  const set = useCallback(
    (next: number) =>
      setTextScale(next).then(
        (saved) => {
          setScale(saved);
          return null;
        },
        (e: unknown) => String(e),
      ),
    [],
  );
  const step = useCallback(
    (which: TextSizeStep) =>
      stepTextScale(which).then(
        (saved) => {
          setScale(saved);
          return null;
        },
        (e: unknown) => String(e),
      ),
    [],
  );
  return { scale, set, step };
}
