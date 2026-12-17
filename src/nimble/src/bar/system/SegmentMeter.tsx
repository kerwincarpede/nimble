import type { CSSProperties } from "react";

export function SegmentMeter({ percent, level }: { percent: number | null; level?: string | null }) {
  return <span className="bar-segments" data-level={level ?? undefined} style={{ "--v": percent ?? 0 } as CSSProperties} aria-hidden="true" />;
}
