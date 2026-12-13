import { Segmented, Switch } from "../app/controls";
import { useHost } from "../app/platform";
import { NumberField, type SetupProps } from "./SetupControls";
import { DEFAULT_ANIMATION_MS, MAX_ANIMATION_MS, type Easing, type TilingSettings } from "./tiling";

const STILL_WHEN = {
  macos: "while macOS is set to Reduce motion",
  windows: "while Animation effects is off in Windows",
  linux: "while animations are off in your desktop’s settings",
};

const EASINGS = [["ease-out", "Ease out"], ["ease-in-out", "Ease in-out"], ["linear", "Linear"]] as const;

export function EasingField({ tiling, disabled, save, shared }: { tiling: TilingSettings; disabled: boolean; save: SetupProps["save"]; shared: string }) {
  return <div className="wp-field"><span>Easing</span>
    <Segmented<Easing> label="Easing" size="sm" value={tiling.animation?.easing ?? "ease-out"}
      onChange={(easing) => void save((current) => ({ ...current, animation: { ...current.animation, easing } }))}
      options={EASINGS.map(([value, label]) => ({ value, label, disabled: disabled ? "Fix the configuration first." : undefined }))} />
    <small className="ws-muted">{shared}</small>
  </div>;
}

export function StillNote() {
  const { platform } = useHost();
  return <p className="ws-muted">Workspace switches don’t animate, and nothing animates {STILL_WHEN[platform]}.</p>;
}

export function RetileAnimation({ tiling, disabled, save }: { tiling: TilingSettings; disabled: boolean; save: SetupProps["save"] }) {
  const animation = tiling.animation ?? {};
  const animate = animation.retile ?? false;
  const setAnimation = (change: NonNullable<TilingSettings["animation"]>) =>
    void save((current) => ({ ...current, animation: { ...current.animation, ...change } }));
  return <section className="wp-dialog-section" aria-labelledby="ws-retile-title">
    <h3 id="ws-retile-title">Animation</h3>
    <div className="ws-toggle"><Switch label="Animate retiling" checked={animate} disabled={disabled}
      onChange={(on) => setAnimation({ retile: on })} /><span aria-hidden="true">Animate retiling</span></div>
    {animate && <>
      <div className="wp-field"><span aria-hidden="true">Duration</span>
        <NumberField label="Duration" hideLabel unit="ms" max={MAX_ANIMATION_MS} value={animation.duration ?? DEFAULT_ANIMATION_MS} disabled={disabled}
          onCommit={(value) => value !== null && setAnimation({ duration: value })} /></div>
      <EasingField tiling={tiling} disabled={disabled} save={save} shared="Scrolling uses the same easing." />
    </>}
    <small className="ws-muted">Windows glide into place in Tiles, Accordion and Zones.</small>
    {animate && <StillNote />}
  </section>;
}
