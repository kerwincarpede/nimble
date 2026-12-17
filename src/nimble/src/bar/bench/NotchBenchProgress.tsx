import { useLayoutEffect, useRef, type CSSProperties, type FocusEvent, type ReactNode, type RefObject } from "react";
import { Glyph } from "../../workspace/Plate";
import { notchPath } from "../notchPath";
import type { BenchItemKind, BenchProgress } from "../api";
import {
  benchCopy,
  benchTone,
  hasProblem,
  isTerminal,
  plateColour,
  plateGlyph,
  progressPercent,
} from "./benchProgress";
import "./bench.css";

interface Props {
  bench: BenchProgress;
  open: boolean;
  nodeRef?: RefObject<HTMLDivElement | null>;
  onPointerEnter: () => void;
  onPointerLeave: () => void;
  onFocus?: () => void;
  onBlur?: (event: FocusEvent<HTMLElement>) => void;
  onOpenDetails: () => void;
}

function kindGlyph(kind: BenchItemKind | null | undefined): ReactNode {
  if (kind === "command") {
    return (
      <svg viewBox="0 0 28 28" aria-hidden="true">
        <rect width="28" height="28" rx="7" fill="var(--bench-cmd-bg)" />
        <path d="M7.6 10l4.4 4-4.4 4" fill="none" stroke="var(--ty-cmd)" strokeWidth="2.3" strokeLinecap="round" strokeLinejoin="round" />
        <line x1="13.8" y1="18" x2="20.2" y2="18" stroke="var(--signal)" strokeWidth="2.2" strokeLinecap="round" />
      </svg>
    );
  }
  if (kind === "url") {
    return (
      <svg viewBox="0 0 28 28" aria-hidden="true">
        <rect width="28" height="28" rx="7" fill="var(--bench-url-bg)" />
        <circle cx="14" cy="14" r="7.5" fill="none" stroke="var(--ty-url)" strokeWidth="1.9" />
        <ellipse cx="14" cy="14" rx="3.5" ry="7.5" fill="none" stroke="var(--ty-url)" strokeWidth="1.5" />
        <line x1="6.8" y1="14" x2="21.2" y2="14" stroke="var(--ty-url)" strokeWidth="1.5" />
      </svg>
    );
  }
  if (kind === "folder") {
    return (
      <svg viewBox="0 0 28 28" aria-hidden="true">
        <rect width="28" height="28" rx="7" fill="var(--bench-folder-bg)" />
        <path d="M6.5 9.5a2 2 0 0 1 2-2h3.4l1.7 2H19.5a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2h-11a2 2 0 0 1-2-2z" fill="none" stroke="var(--ty-folder)" strokeWidth="1.9" strokeLinejoin="round" />
      </svg>
    );
  }
  return (
    <svg viewBox="0 0 28 28" aria-hidden="true">
      <rect width="28" height="28" rx="7" fill="var(--bench-app-bg)" />
      <rect x="7" y="7" width="14" height="14" rx="3.5" fill="none" stroke="var(--ty-app)" strokeWidth="2" />
      <circle cx="11" cy="11.2" r="1.2" fill="var(--ty-app)" />
      <circle cx="14.6" cy="11.2" r="1.2" fill="var(--ty-app)" />
    </svg>
  );
}

function outcomeGlyph(tone: "ok" | "warn" | "bad"): ReactNode {
  if (tone === "ok") {
    return (
      <svg viewBox="0 0 28 28" aria-hidden="true">
        <rect width="28" height="28" rx="7" fill="var(--ok-soft)" />
        <path d="M8 14.5l4.2 4.2 8.2-8.6" fill="none" stroke="var(--ok)" strokeWidth="2.7" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
    );
  }
  if (tone === "warn") {
    return (
      <svg viewBox="0 0 28 28" aria-hidden="true">
        <rect width="28" height="28" rx="7" fill="var(--warn-soft)" />
        <path d="M14 6.2L22 20.8H6L14 6.2z" fill="none" stroke="var(--warn)" strokeWidth="2.1" strokeLinejoin="round" />
        <path d="M14 11.8v3.8M14 18.2h.01" stroke="var(--warn)" strokeWidth="2.2" strokeLinecap="round" />
      </svg>
    );
  }
  return (
    <svg viewBox="0 0 28 28" aria-hidden="true">
      <rect width="28" height="28" rx="7" fill="var(--bad-soft)" />
      <path d="M9.5 9.5l9 9M18.5 9.5l-9 9" fill="none" stroke="var(--bad)" strokeWidth="2.6" strokeLinecap="round" />
    </svg>
  );
}

export function NotchBenchProgress({
  bench,
  open,
  nodeRef,
  onPointerEnter,
  onPointerLeave,
  onFocus,
  onBlur,
  onOpenDetails,
}: Props) {
  const shell = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const element = shell.current;
    if (!element) return;
    const sleeve = element.closest(".bar-centre")?.getBoundingClientRect();
    if (sleeve) {
      element.style.setProperty("--bench-top", `${-sleeve.top}px`);
      element.style.setProperty("--bench-from-w", `${sleeve.width}px`);
    }
    const tokens = getComputedStyle(element);
    const length = (name: string, fallback: number) => {
      const value = Number.parseFloat(tokens.getPropertyValue(name));
      return Number.isNaN(value) ? fallback : value;
    };
    const flare = element.closest(".bar-capsules") ? length("--sleeve-flare", 10) : 0;
    const width = element.offsetWidth;
    const height = element.offsetHeight;
    const canvas = width + 2 * flare;
    element.style.setProperty("--bench-flare", `${flare}px`);
    element.style.setProperty("--bench-closed", notchPath(canvas, {
      width: Math.min(width, sleeve?.width ?? length("--bar-camera-width", 0)),
      height: Math.min(height, sleeve?.bottom ?? length("--notch-height", 0)),
      corner: length("--sleeve-r", 12),
      flare,
    }));
    element.style.setProperty("--bench-opened", notchPath(canvas, {
      width, height, corner: length("--bench-notch-r", 22), flare,
    }));
  });

  const copy = benchCopy(bench);
  const spokenRatio = `${bench.settled} of ${bench.total}`;
  const tone = benchTone(bench);
  const terminal = isTerminal(bench);
  const problem = terminal && hasProblem(bench);
  const percent = progressPercent(bench.settled, bench.total);
  const active = bench.state === "running";
  const settledClean = bench.state === "finished" && !hasProblem(bench);
  const pose = active ? "active" : settledClean ? "settled" : "error";
  const stepKey = `${bench.id}:${bench.currentLabel ?? ""}:${bench.currentKind ?? ""}:${bench.state}`;
  const colour = plateColour(bench);
  const glyph = plateGlyph(bench);
  const showAppImage = (bench.state === "running" || bench.state === "cancelling")
    && bench.currentKind === "app"
    && Boolean(bench.currentIcon);

  return (
    <div ref={shell} className="bar-bench-shell" data-open={open || undefined}>
      <div className="bar-bench-surface">
        <div
          ref={nodeRef}
          className="bar-bench"
          data-open={open || undefined}
          data-tone={tone}
          data-mode={bench.mode}
          data-problem={problem || undefined}
          inert={!open || undefined}
          style={{ "--bench-offset": String(100 - percent) } as CSSProperties}
          onPointerEnter={onPointerEnter}
          onPointerLeave={onPointerLeave}
          onFocus={onFocus}
          onBlur={onBlur}
          role="status"
          aria-live="polite"
          aria-label={`${bench.profileName}: ${copy.title}, ${spokenRatio}`}
        >
          <div className="bar-bench-ears">
            <div className="bar-bench-ear-left">
              <span className={`bar-bench-plate c${colour}`} aria-hidden="true">
                <Glyph shape={glyph} />
              </span>
              <span className="bar-bench-name" title={bench.profileName}>{bench.profileName}</span>
              <span className={`bar-bench-mode${bench.mode === "switch" ? " is-switch" : ""}`}>
                {bench.mode === "switch" && <span aria-hidden="true">→ </span>}{copy.modeLabel}
              </span>
            </div>
            <div className="bar-bench-ear-right">
              <span className={`bar-bench-ratio ${tone}`}>
                <span aria-hidden="true">{copy.ratio}</span>
                <span className="visually-hidden">{spokenRatio}</span>
              </span>
            </div>
          </div>

          <div className="bar-bench-chin">
            <div className="bar-bench-icon-slot" data-pose={pose}>
              <span key={stepKey} className={`bar-bench-icon-tile${active ? " swap-in" : ""}`}>
                {bench.state === "finished" || bench.state === "cancelled"
                  ? outcomeGlyph(tone === "ok" ? "ok" : tone === "bad" ? "bad" : "warn")
                  : showAppImage
                    ? <img className="bar-bench-app-img" src={bench.currentIcon ?? undefined} alt="" />
                    : kindGlyph(bench.currentKind)}
              </span>
            </div>

            <div className="bar-bench-copy">
              <div className={`bar-bench-title ${tone}`} title={copy.title}>{copy.title}</div>
              <div className="bar-bench-sub">
                <span className="bar-bench-dot" data-kind={copy.dotKind} aria-hidden="true" />
                <span className="bar-bench-sub-text" title={copy.subtitle}>{copy.subtitle}</span>
              </div>
            </div>

            <div className="bar-bench-right">
              {problem ? (
                <button type="button" className="bar-bench-details" onClick={onOpenDetails}>
                  Details <span aria-hidden="true">↗</span>
                </button>
              ) : (
                <div className="bar-bench-ring" aria-hidden="true">
                  <svg className="bar-bench-ring-svg" viewBox="0 0 36 36">
                    <circle className="bar-bench-ring-track" cx="18" cy="18" r="15" />
                    <circle className="bar-bench-ring-arc" cx="18" cy="18" r="15" pathLength={100} />
                  </svg>
                  <span className={`bar-bench-ring-center${settledClean ? " ok" : ""}`}>
                    {settledClean ? (
                      <svg width="13" height="13" viewBox="0 0 14 14" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round">
                        <path d="M2.5 7.3l3.1 3.1 6-6.3" />
                      </svg>
                    ) : `${percent}%`}
                  </span>
                </div>
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
