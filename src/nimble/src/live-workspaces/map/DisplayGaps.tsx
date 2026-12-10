import { Switch } from "../../app/controls";
import GapDiagram from "../GapDiagram";
import {
  clearDisplayGaps, effectiveGaps, hasOwnGaps, ownValues, ruleFor, setDisplayGap, type DisplayInfo, type TilingSettings,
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
          <GapDiagram name={display.name} label={`Gaps on ${display.name}`} values={values} shared={shared} disabled={disabled}
            onCommit={(key, value) => saveTiling?.((current) => setDisplayGap(current, display, displays, key, value))} />
          <small className="ws-muted">In points. Empty fields use the shared gaps, shown in grey.</small>
        </>
        : <p className="ws-muted">Shared gaps: {summary} · {effective.top} top · {effective.bottom} bottom · {effective.left} left · {effective.right} right.</p>}
    </section>
  );
}
