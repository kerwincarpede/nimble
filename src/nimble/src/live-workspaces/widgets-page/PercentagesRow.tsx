import { useId, type CSSProperties } from "react";
import { Switch } from "../../app/controls";
import type { BarPreview } from "../../bar/api";
import { presetStyle } from "../../bar/presetStyle";
import type { Theme } from "../../bar/themes/themes";
import { UndoButton } from "../themes-page/SectionHead";
import SettingRow from "../themes-page/SettingRow";
import type { Undo } from "../themes-page/useChanges";

function PercentagesPicture({ on, bar }: { on: boolean; bar?: BarPreview }) {
  const { style, data } = presetStyle(bar?.display.preset);
  return (
    <span className="tp-pic tp-bar-pic tp-percent-pic" aria-hidden="true" style={style as CSSProperties} data-themed={data["data-skin"] ? true : undefined}>
      <i>
        <svg viewBox="0 0 24 24">
          <rect x="2.5" y="7" width="16.6" height="10" rx="2.8" fill="none" stroke="currentColor" strokeWidth="1.7" />
          <path d="M21 10.8v2.4M5.7 9.8v4.4M9.1 9.8v4.4M12.5 9.8v4.4" stroke="currentColor" strokeWidth="2.2" />
        </svg>
        {on && <span>82%</span>}
      </i>
    </span>
  );
}

export default function PercentagesRow({ shown, theme, bar, undo, onChange }: {
  shown: boolean;
  theme: Theme | null;
  bar?: BarPreview;
  undo?: Undo;
  onChange: (shown: boolean) => void;
}) {
  const line = useId();
  const never = theme?.capsuleValues === "hover";
  const text = never ? `${theme.name} shows no numbers in the bar.` : shown ? "Numbers beside the icons" : "Icons and rings only. Panels keep the numbers.";
  return (
    <SettingRow title="Percentages" line={<span id={line}>{text}</span>} picture={<PercentagesPicture on={shown && !never} bar={bar} />}>
      {undo && !never && <UndoButton undo={undo} />}
      <Switch label="Show percentages" checked={shown} disabled={never} describedBy={line} onChange={onChange} />
    </SettingRow>
  );
}
