import { useState } from "react";
import { Segmented } from "../app/controls";
import Dialog from "../app/Dialog";
import {
  boundedSize, DEFAULT_MAIN_SIZE, MAIN_SIDES, MAIN_SIZES, mainAndStackFrames, mainAndStackSettings, resolveSide, saveMainAndStack,
  type MainAndStack, type MainSide, type NewWindow, type StackStyle,
} from "./mainAndStack";
import { NumberField, type SetupProps } from "./SetupControls";

type Shape = "display" | "ultrawide" | "portrait";

const SHAPES: Record<Exclude<Shape, "display">, { width: number; height: number; name: string }> = {
  ultrawide: { width: 3440, height: 1440, name: "An ultrawide display" },
  portrait: { width: 1080, height: 1920, name: "A portrait display" },
};

const SIDE_NAMES: Record<Exclude<MainSide, "auto">, string> = { left: "left", right: "right", top: "top", bottom: "bottom", centre: "centre" };

const SAMPLE_WINDOWS = 4;

export function MainAndStackPreview({ width, height, bounds, name, settings }: {
  width: number; height: number; bounds?: { width: number; height: number }; name: string; settings: MainAndStack;
}) {
  const gap = Math.max(width, height) / 100;
  const area = { x: gap, y: gap, width: width - gap * 2, height: height - gap * 2 };
  const whole = bounds ?? { width, height };
  const side = resolveSide(settings.side, whole.width, whole.height);
  const frames = mainAndStackFrames(area, { ...settings, side }, SAMPLE_WINDOWS, gap);
  const where = side === "centre" ? "in the centre" : `on the ${SIDE_NAMES[side]}`;
  const auto = settings.side === "auto" ? "Auto puts the main window" : "The main window is";
  return (
    <div className={`ws-preview wp-main-stack-preview${height > width ? " portrait" : ""}`} role="img"
      aria-label={`${name}: ${auto} ${where} at ${settings.size}%, with ${SAMPLE_WINDOWS - 1} windows in ${settings.stack === "accordion" ? "an Accordion" : "Tiles"} stack.`}>
      <svg viewBox={`0 0 ${width} ${height}`} aria-hidden="true">
        <rect className="ws-preview-screen" x={0} y={0} width={width} height={height} rx={width / 80} />
        {frames.map((frame, index) => (
          <rect key={index} className={`ws-preview-tile ${index === 0 ? "front" : "back"}`} {...frame} rx={width / 160} />
        ))}
      </svg>
    </div>
  );
}

export default function MainAndStackDialog({ snapshot, disabled, save, onClose }: Omit<SetupProps, "saveStatus"> & { onClose: () => void }) {
  const tiling = snapshot.tiling ?? {};
  const settings = mainAndStackSettings(tiling);
  const { displays } = snapshot.status;
  const shown = displays.find((display) => display.primary) ?? displays[0];
  const [shape, setShape] = useState<Shape>(shown?.workArea ? "display" : "ultrawide");
  const sample = shape === "display" && shown?.workArea
    ? { width: shown.workArea.width, height: shown.workArea.height, bounds: shown.bounds, name: shown.name }
    : SHAPES[shape === "display" ? "ultrawide" : shape];
  const change = (next: Partial<MainAndStack>) => void save((current) => saveMainAndStack(current, next));
  return (
    <Dialog title="Main and stack" eyebrow="Layout and spacing" className="ws-dialogue wp-layout-dialog" onClose={onClose}
      footer={<button type="button" className="btn ink" onClick={onClose}>Done</button>}>
      <div className="dlg-body">
        <div className="wp-spacing-preview">
          <MainAndStackPreview {...sample} settings={settings} />
          <Segmented<Shape> label="Preview display" size="sm" value={shape} onChange={setShape}
            options={[
              ...(shown?.workArea ? [{ value: "display" as const, label: shown.name }] : []),
              { value: "ultrawide", label: "Ultrawide" }, { value: "portrait", label: "Portrait" },
            ]} />
        </div>
        <div className="wp-field">
          <span aria-hidden="true">Main side</span>
          <Segmented<MainSide> label="Main side" size="sm" value={settings.side} onChange={(side) => !disabled && change({ side })}
            options={MAIN_SIDES.map(({ value, label }) => ({ value, label, disabled: disabled ? "Not available" : undefined }))} />
          <small className="ws-muted">Auto uses the centre on an ultrawide display, the left on other landscape displays and the top on portrait ones.</small>
        </div>
        <div className="wp-field">
          <span aria-hidden="true">Main size</span>
          <NumberField label="Main size" hideLabel unit="%" max={100} clamp={MAIN_SIZES} value={settings.size} placeholder={DEFAULT_MAIN_SIZE} disabled={disabled}
            onCommit={(value) => value !== null && change({ size: boundedSize(value) })} />
          <small className="ws-muted">The main area’s share of the display, from 20 to 80%.</small>
        </div>
        <div className="wp-field">
          <span aria-hidden="true">Stack</span>
          <Segmented<StackStyle> label="Stack" size="sm" value={settings.stack} onChange={(stack) => !disabled && change({ stack })}
            options={([{ value: "tiles", label: "Tiles" }, { value: "accordion", label: "Accordion" }] as const).map((option) => ({ ...option, disabled: disabled ? "Not available" : undefined }))} />
          <small className="ws-muted">A stack too small for Tiles becomes an Accordion anyway.</small>
        </div>
        <div className="wp-field">
          <span aria-hidden="true">New window</span>
          <Segmented<NewWindow> label="New window" size="sm" value={settings.newWindow} onChange={(newWindow) => !disabled && change({ newWindow })}
            options={([{ value: "stack", label: "Top of the stack" }, { value: "main", label: "Main area" }] as const).map((option) => ({ ...option, disabled: disabled ? "Not available" : undefined }))} />
        </div>
      </div>
    </Dialog>
  );
}
