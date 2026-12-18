import { useEffect, useState } from "react";

const SETTLE_MS = 5000;

export function PowerSwitch({ label, on, shownLabel = false, onTurn, onFailure }: {
  label: string;
  on: boolean;
  shownLabel?: boolean;
  onTurn: (on: boolean) => Promise<void>;
  onFailure: (failure: string | null) => void;
}) {
  const [pending, setPending] = useState<boolean | null>(null);
  const [answered, setAnswered] = useState(false);
  if (pending !== null && pending === on) setPending(null);
  useEffect(() => {
    if (pending === null || !answered) return;
    const timer = setTimeout(() => setPending(null), SETTLE_MS);
    return () => clearTimeout(timer);
  }, [pending, answered]);
  const checked = pending ?? on;
  const turn = () => {
    if (pending !== null) return;
    const next = !checked;
    setPending(next);
    setAnswered(false);
    onFailure(null);
    onTurn(next).then(() => setAnswered(true), (error: unknown) => {
      setPending(null);
      onFailure(String(error));
    });
  };
  return (
    <span className="bar-power">
      {shownLabel && <span aria-hidden="true">{label}</span>}
      <button type="button" role="switch" className="bar-switch" aria-label={label} aria-checked={checked}
        aria-busy={pending !== null || undefined} onClick={turn} />
    </span>
  );
}
