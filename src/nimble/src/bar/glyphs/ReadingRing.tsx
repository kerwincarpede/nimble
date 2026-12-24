import type { ReactNode } from "react";
import "./reading-ring.css";

export function ReadingRing({ percent, children }: { percent: number | null; children: ReactNode }) {
  const value = percent === null ? 0 : Math.min(100, Math.max(0, percent));
  return (
    <span className="bar-reading-ring" data-empty={percent === null || undefined}>
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <circle className="bar-reading-ring-track" cx="12" cy="12" r="10.5" />
        {value > 0 && <circle className="bar-reading-ring-arc" cx="12" cy="12" r="10.5" pathLength="100" strokeDasharray={`${value} 100`} />}
      </svg>
      {children}
    </span>
  );
}
