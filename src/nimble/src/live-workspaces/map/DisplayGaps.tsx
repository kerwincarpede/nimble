import { Switch } from "../../app/controls";
import { NumberField } from "../SetupControls";
import {
  clearDisplayGaps, effectiveGaps, hasOwnGaps, ownValues, ruleFor, setDisplayGap, type DisplayInfo, type Gaps, type TilingSettings,
} from "../tiling";

export default function DisplayGaps({ display, displays, tiling, saveTiling }: {
  display: DisplayInfo;
  displays: DisplayInfo[];
  tiling: TilingSettings | null;
  saveTiling?: (update: (settings: TilingSettings) => TilingSettings) => void;
}) {
  const settings = tiling ?? {};
  const own = hasOwnGaps(settings, display, displays);
  const rules = settings.displays ?? [];
  const index = ruleFor(rules, display, displays);
  const values = index >= 0 ? ownValues(rules[index]) : {};
  const shared = effectiveGaps({ ...settings, displays: [] }, undefined, displays);
  const effective = effectiveGaps(settings, display, displays);
  const disabled = !saveTiling;
  const field = (key: keyof Gaps, label: string) => (
    <NumberField label={label} accessibleName={`${display.name} ${label}`} unit="" optional bold={values[key] !== undefined}
      value={values[key]} placeholder={shared[key]} disabled={disabled}
      onCommit={(value) => saveTiling?.((current) => setDisplayGap(current, display, displays, key, value))} />
  );
  const summary = effective.horizontal === effective.vertical ? `${effective.horizontal} between` : `${effective.horizontal} side by side · ${effective.vertical} stacked`;
  return (
    <section className="ws-card" aria-labelledby="ws-display-gaps">
      <h3 id="ws-display-gaps">Gaps</h3>
      <div className="ws-toggle">
        <Switch label={`Own gaps for ${display.name}`} checked={own} disabled={disabled}
          onChange={(on) => saveTiling?.((current) => on
            ? setDisplayGap(current, display, displays, "horizontal", effectiveGaps(current, display, displays).horizontal)
            : clearDisplayGaps(current, display, displays))} />
        <span aria-hidden="true">Own gaps for {display.name}</span>
      </div>
      {own
        ? <>
          <div className="ws-gap-diagram" role="group" aria-label={`Gaps on ${display.name}`}>
            <div className="ws-gap-edge top">{field("top", "Top")}</div>
            <div className="ws-gap-edge left">{field("left", "Left")}</div>
            <div className="ws-gap-screen">
              <span className="ws-gap-tile first" aria-hidden="true" />
              <div className="ws-gap-between across">{field("horizontal", "Side by side")}</div>
              <span className="ws-gap-tile upper" aria-hidden="true" />
              <div className="ws-gap-between down">{field("vertical", "Stacked")}</div>
              <span className="ws-gap-tile lower" aria-hidden="true" />
            </div>
            <div className="ws-gap-edge right">{field("right", "Right")}</div>
            <div className="ws-gap-edge bottom">{field("bottom", "Bottom")}</div>
          </div>
          <small className="ws-muted">In points. Empty fields use the shared gaps, shown in grey.</small>
        </>
        : <p className="ws-muted">Shared gaps: {summary} · {effective.top} top · {effective.bottom} bottom · {effective.left} left · {effective.right} right.</p>}
    </section>
  );
}
