import { seconds } from "./format";
import { tabIds } from "./tabs";
import { useId, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from "react";

export interface SegmentOption<T extends string> {
  value: T;
  label: ReactNode;
  disabled?: string;
}

interface SegmentedProps<T extends string> {
  label: string;
  options: SegmentOption<T>[];
  value: T;
  onChange: (value: T) => void;
  size?: "sm";
  full?: boolean;
  role?: "radiogroup" | "nav" | "tablist";
  id?: string;
}

export function Segmented<T extends string>({ label, options, value, onChange, size, full, role = "radiogroup", id = "seg" }: SegmentedProps<T>) {
  const root = useRef<HTMLDivElement>(null);
  const [thumb, setThumb] = useState<{ width: number; left: number } | null>(null);
  const [ready, setReady] = useState(false);
  const why = useId();

  useLayoutEffect(() => {
    const place = () => {
      const on = root.current?.querySelector<HTMLButtonElement>(`button[data-value="${CSS.escape(value)}"]`);
      setThumb(on && on.offsetWidth ? { width: on.offsetWidth, left: on.offsetLeft } : null);
    };
    place();
    const frame = requestAnimationFrame(() => setReady(true));
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(place);
    if (root.current) observer?.observe(root.current);
    return () => {
      cancelAnimationFrame(frame);
      observer?.disconnect();
    };
  }, [value, options.length]);

  const className = ["seg", size, full ? "full" : "", ready ? "ready" : ""].filter(Boolean).join(" ");
  const stop = options.find((option) => option.value === value && !option.disabled)?.value ?? options.find((option) => !option.disabled)?.value;
  const buttons = options.map((option, index) => {
    const on = option.value === value;
    const ids = tabIds(id, option.value);
    const state = role === "nav"
      ? { "aria-current": on ? ("page" as const) : undefined }
      : role === "tablist"
        ? { role: "tab", id: ids.tab, "aria-selected": on, "aria-controls": ids.panel, tabIndex: on ? 0 : -1 }
        : { role: "radio", "aria-checked": on, tabIndex: option.value === stop ? 0 : -1 };
    return (
      <button
        key={option.value}
        type="button"
        data-value={option.value}
        disabled={!!option.disabled}
        title={option.disabled}
        aria-describedby={option.disabled ? `${why}-${index}` : undefined}
        onClick={() => onChange(option.value)}
        {...state}
      >
        {option.label}
      </button>
    );
  });
  // A title is only a hover hint, so screen readers get each unavailable choice's reason as hidden text too.
  const reasons = options.map((option, index) =>
    option.disabled ? <span key={option.value} id={`${why}-${index}`} className="visually-hidden">{option.disabled}</span> : null,
  );
  const thumbEl = (
    <span className="seg-thumb" aria-hidden="true" style={thumb ? { width: thumb.width, transform: `translateX(${thumb.left}px)` } : undefined} />
  );
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const forward = event.key === "ArrowRight" || (role === "radiogroup" && event.key === "ArrowDown");
    const back = event.key === "ArrowLeft" || (role === "radiogroup" && event.key === "ArrowUp");
    const step = forward ? 1 : back ? -1 : 0;
    if (!step) return;
    const usable = options.filter((option) => !option.disabled);
    const at = usable.findIndex((option) => option.value === value);
    const next = usable[(at + step + usable.length) % usable.length];
    event.preventDefault();
    onChange(next.value);
    root.current?.querySelector<HTMLButtonElement>(`button[data-value="${CSS.escape(next.value)}"]`)?.focus();
  };
  if (role === "tablist") {
    return (
      <>
        <div ref={root} className={className} role="tablist" aria-label={label} onKeyDown={onKeyDown}>
          {thumbEl}
          {buttons}
        </div>
        {reasons}
      </>
    );
  }
  return role === "nav" ? (
    <>
      <nav ref={root} className={className} aria-label={label}>
        {thumbEl}
        {buttons}
      </nav>
      {reasons}
    </>
  ) : (
    <>
      <div ref={root} className={className} role="radiogroup" aria-label={label} onKeyDown={onKeyDown}>
        {thumbEl}
        {buttons}
      </div>
      {reasons}
    </>
  );
}

export function Switch({ label, checked, onChange, disabled, describedBy }: {
  label: string;
  checked: boolean;
  onChange: (next: boolean) => void;
  disabled?: boolean;
  describedBy?: string;
}) {
  return <button type="button" role="switch" className="sw" aria-label={label} aria-checked={checked}
    aria-describedby={describedBy} disabled={disabled} onClick={() => onChange(!checked)} />;
}

interface FaderProps {
  label: string;
  min: number;
  max: number;
  step: number;
  value: number;
  tick: number;
  major: number;
  disabled?: boolean;
  onChange: (value: number) => void;
}

export function Fader({ label, min, max, step, value, tick, major, disabled, onChange }: FaderProps) {
  const ticks = Array.from({ length: Math.round((max - min) / tick) + 1 }, (_, i) => min + i * tick);
  const percent = ((value - min) / (max - min)) * 100;
  return (
    <div className="fader">
      <div className="fader-track">
        <input
          type="range"
          aria-label={label}
          aria-valuetext={seconds(value)}
          min={min}
          max={max}
          step={step}
          value={value}
          disabled={disabled}
          style={{ "--p": `${percent}%` } as CSSProperties}
          onChange={(event) => onChange(Number(event.target.value))}
        />
        <div className="ticks" aria-hidden="true">
          {ticks.map((at) => <span key={at} className={at % major === 0 ? "maj" : undefined} />)}
        </div>
        <div className="scale" aria-hidden="true">
          <span>{seconds(min)}</span>
          <span>{seconds(max)}</span>
        </div>
      </div>
      <output className="readout">{seconds(value)}</output>
    </div>
  );
}
