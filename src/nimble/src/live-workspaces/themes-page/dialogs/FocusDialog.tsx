import { useEffect, useRef, type CSSProperties, type ReactNode } from "react";
import { Segmented } from "../../../app/controls";
import Dialog from "../../../app/Dialog";
import { Icon } from "../../../app/icons";
import { useHost } from "../../../app/platform";
import type { FocusOverrides, FocusStyle, ThemeFocus } from "../../../bar/api";
import { accentNow } from "../../../focus/accentNow";
import { canDraw, effectiveFocus, hexOf, rangeFill, sparseFocus, type HighlightSettings, type LookKey } from "../../../focus/highlight";
import SupportNote from "../../../focus/SupportNote";
import { useHighlightSupport } from "../../../focus/useHighlightSupport";
import FocusLooks from "./FocusLooks";
import FocusPreview from "./FocusPreview";
import FocusWhen from "./FocusWhen";
import { useLookDraft } from "./useLookDraft";
import "./focus-dialog.css";

type ColorChoice = "theme" | "accent" | "system" | "desk" | "custom";

const SET_ROUNDNESS = 16;
const REACHABLE = 'input, [role="radio"][aria-checked="true"]';

function colorChoice(color: string): ColorChoice {
  return color === "theme" || color === "accent" || color === "system" || color === "desk" ? color : "custom";
}

function Setting({ title, hint, changed, resetLabel, onReset, children }: {
  title: string;
  hint?: string;
  changed: boolean;
  resetLabel: string;
  onReset: () => void;
  children: ReactNode;
}) {
  const control = useRef<HTMLDivElement>(null);
  const returning = useRef(false);
  useEffect(() => {
    if (changed || !returning.current) return;
    returning.current = false;
    control.current?.querySelector<HTMLElement>(REACHABLE)?.focus();
  }, [changed]);
  return (
    <div className="fd-set">
      <span aria-hidden="true">{title}</span>
      <div ref={control} className="fd-control">{children}</div>
      {changed && <button type="button" className="icon-btn" aria-label={resetLabel} title={resetLabel} onClick={() => {
        returning.current = true;
        onReset();
      }}><Icon name="undo" /></button>}
      {hint && <p>{hint}</p>}
    </div>
  );
}

function Range({ label, min, max, value, unit, onChange }: { label: string; min: number; max: number; value: number; unit: string; onChange: (value: number) => void }) {
  return (
    <span className="fd-range">
      <input type="range" aria-label={label} aria-valuetext={`${value}${unit}`} min={min} max={max} value={value}
        style={{ "--p": `${rangeFill(value, min, max)}%` } as CSSProperties} onChange={(event) => onChange(Number(event.target.value))} />
      <output className="mono">{value}{unit}</output>
    </span>
  );
}

export default function FocusDialog({ theme, focus, highlight, onChange, onHighlight, onClose }: {
  theme: { id: string; name: string };
  focus: ThemeFocus;
  highlight: HighlightSettings;
  onChange: (overrides: FocusOverrides) => void;
  onHighlight: (next: HighlightSettings) => Promise<boolean>;
  onClose: () => void;
}) {
  const { platform } = useHost();
  const support = useHighlightSupport();
  const done = useRef<HTMLButtonElement>(null);
  const { defaults, accent } = focus;
  const [look, change] = useLookDraft(effectiveFocus(focus), (next) => onChange(sparseFocus(next, defaults)));
  const color = colorChoice(look.color);
  const corners = look.roundness === "auto" ? "auto" : "set";
  const themed = Object.keys(sparseFocus(look, defaults)).length === 0;
  const tune = (next: Partial<FocusStyle>, dragging = false) => change({ ...look, ...next }, dragging);
  const setting = (key: LookKey, name: string) => ({
    changed: look[key] !== defaults[key],
    resetLabel: `Use ${theme.name}’s ${name}`,
    onReset: () => tune({ [key]: defaults[key] }),
  });

  return (
    <Dialog title={`${theme.name} window focus`} className="focus-dialog" onClose={onClose}
      below={<p className="fd-scope">Changes apply to {theme.name} on every display.</p>}
      footer={<>
        <button type="button" className="link-btn" disabled={themed} onClick={() => {
          change(defaults);
          done.current?.focus();
        }}>Reset to {theme.name}</button>
        <button ref={done} type="button" className="btn ink" onClick={onClose}>Done</button>
      </>}>
      <div className="dlg-body">
        {!highlight.enabled && support && canDraw(support) && <div className="notice info fd-off">
          <Icon name="info" />
          <span>Window focus is off. Turn it on to see your changes on your windows.</span>
          <button type="button" className="btn sm" onClick={() => {
            done.current?.focus();
            void onHighlight({ ...highlight, enabled: true });
          }}>Turn on</button>
        </div>}
        <SupportNote support={support} look={look} accent={accent} />
        <div className="fd-main">
          <div className="fd-side">
            <FocusPreview look={look} accent={accent} platform={platform} autoRadius={support?.autoRadius} />
            <FocusLooks look={look} defaults={defaults} highlight={highlight} onLook={change} onHighlight={onHighlight} />
          </div>
          <div className="fd-settings" role="group" aria-label={`${theme.name} focus style`}>
            <Setting title="Colour" {...setting("color", "colour")}
              hint={color === "desk" ? "Uses the Workspace colour. Windows without a Workspace use the accent." : undefined}>
              <Segmented<ColorChoice> size="sm" full label="Colour" value={color}
                onChange={(next) => tune({ color: next === "custom" ? hexOf(look.color, accentNow(accent)) : next })} options={[
                  { value: "theme", label: "Theme", hint: `The accent of ${theme.name}’s palette` },
                  { value: "accent", label: "Accent", hint: "Nimble’s accent" },
                  { value: "system", label: "System", hint: "Your system’s accent" },
                  { value: "desk", label: "Workspace" },
                  { value: "custom", label: "Custom" },
                ]} />
              {color === "custom" && <label className="fd-custom">
                <input type="color" aria-label="Custom colour" value={hexOf(look.color)} onChange={(event) => tune({ color: event.target.value.toLowerCase() }, true)} />
                <span className="mono" aria-hidden="true">{look.color}</span>
              </label>}
            </Setting>
            <Setting title="Opacity" {...setting("opacity", "opacity")}>
              <Range label="Opacity" min={10} max={100} value={look.opacity} unit="%" onChange={(opacity) => tune({ opacity }, true)} />
            </Setting>
            <Setting title="Style" {...setting("mark", "style")}>
              <Segmented<FocusStyle["mark"]> size="sm" full label="Style" value={look.mark} onChange={(mark) => tune({ mark })} options={[
                { value: "frame", label: "Frame" },
                { value: "aura", label: "Aura" },
              ]} />
            </Setting>
            {look.mark === "frame" && <Setting title="Blend" {...setting("blend", "blend")}>
              <Range label="Blend" min={0} max={100} value={look.blend} unit="%" onChange={(blend) => tune({ blend }, true)} />
            </Setting>}
            <Setting title="Width" {...setting("width", "width")}>
              <Range label="Width" min={1} max={12} value={look.width} unit=" px" onChange={(width) => tune({ width }, true)} />
            </Setting>
            <Setting title="Roundness" {...setting("roundness", "roundness")}>
              <Segmented<"auto" | "set"> size="sm" label="Roundness" value={corners} onChange={(next) => {
                if (next !== corners) tune({ roundness: next === "auto" ? "auto" : defaults.roundness === "auto" ? SET_ROUNDNESS : defaults.roundness });
              }} options={[
                  { value: "auto", label: "Automatic", hint: "Matches the window’s corners" },
                  { value: "set", label: "Custom" },
                ]} />
              {look.roundness !== "auto" && <Range label="Corner size" min={0} max={24} value={look.roundness} unit=" px" onChange={(roundness) => tune({ roundness }, true)} />}
            </Setting>
            <Setting title="Placement" {...setting("placement", "placement")}>
              <Segmented<FocusStyle["placement"]> size="sm" full label="Placement" value={look.placement} onChange={(placement) => tune({ placement })} options={[
                { value: "outside", label: "Outside" },
                { value: "center", label: "On the edge" },
                { value: "inside", label: "Inside" },
              ]} />
            </Setting>
            <Setting title="Motion" {...setting("motion", "motion")}>
              <Segmented<FocusStyle["motion"]> size="sm" full label="Motion" value={look.motion} onChange={(motion) => tune({ motion })} options={[
                { value: "jump", label: "Jump" },
                { value: "glide", label: "Glide" },
              ]} />
            </Setting>
          </div>
        </div>
        <FocusWhen highlight={highlight} onHighlight={onHighlight} />
      </div>
    </Dialog>
  );
}
