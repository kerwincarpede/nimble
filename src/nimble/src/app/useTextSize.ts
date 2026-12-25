import { useCallback, useEffect, useState } from "react";
import { useConfigReload, useLatestReply } from "../runtime/usePageEvent";
import { setTextScale, stepTextScale, textScale, TEXT_SCALE, type TextSizeStep } from "./textSize";

export interface TextSize {
  scale: number;
  set: (scale: number) => Promise<string | null>;
  step: (step: TextSizeStep) => Promise<string | null>;
}

export function useTextSize(): TextSize {
  const [scale, setScale] = useState(TEXT_SCALE.initial);
  const replies = useLatestReply();
  const read = useCallback(() => {
    const current = replies.ask();
    textScale().then((saved) => { if (current()) setScale(saved); }).catch(() => {});
  }, [replies]);
  useEffect(read, [read]);
  useConfigReload(read);
  const save = useCallback(
    (request: Promise<number>) =>
      request.then(
        (saved) => {
          replies.settle();
          setScale(saved);
          return null;
        },
        (e: unknown) => String(e),
      ),
    [replies],
  );
  const set = useCallback((next: number) => save(setTextScale(next)), [save]);
  const step = useCallback((which: TextSizeStep) => save(stepTextScale(which)), [save]);
  return { scale, set, step };
}
