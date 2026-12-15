import { useEffect, useState } from "react";
import { highlight } from "./api";
import type { HighlightSupport } from "./highlight";

export function useHighlightSupport(): HighlightSupport | null {
  const [support, setSupport] = useState<HighlightSupport | null>(null);
  useEffect(() => {
    highlight({ kind: "support" }).then(setSupport).catch(() => {});
  }, []);
  return support;
}
