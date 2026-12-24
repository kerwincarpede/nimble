import { useId, type CSSProperties, type ReactNode } from "react";
import "./reading-ring.css";

export function ReadingRing({ percent, className, children }: { percent: number | null; className?: string; children: ReactNode }) {
  const gradient = `ring-${useId().replace(/[^\w-]/g, "")}`;
  const value = percent === null ? 0 : Math.min(100, Math.max(0, percent));
  return (
    <span className={className ? `bar-reading-ring ${className}` : "bar-reading-ring"} data-empty={percent === null || undefined}
      style={{ "--ring-gradient": `url(#${gradient})` } as CSSProperties}>
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <defs>
          <linearGradient id={gradient} gradientUnits="userSpaceOnUse" x1="22.5" y1="12" x2="1.5" y2="12">
            <stop className="bar-reading-ring-from" /><stop className="bar-reading-ring-to" offset="1" />
          </linearGradient>
        </defs>
        <circle className="bar-reading-ring-track" cx="12" cy="12" r="10.5" />
        {value > 0 && <circle className="bar-reading-ring-arc" cx="12" cy="12" r="10.5" pathLength="100" strokeDasharray={`${value} 100`} />}
      </svg>
      {children}
    </span>
  );
}
