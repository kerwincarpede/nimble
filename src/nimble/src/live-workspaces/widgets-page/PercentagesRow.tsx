import { useId, type CSSProperties } from "react";
import { Switch } from "../../app/controls";
import { Icon } from "../../app/icons";
import type { BarPreview, CapsuleId } from "../../bar/api";
import { presetStyle } from "../../bar/presetStyle";
import type { Theme } from "../../bar/themes/themes";
import { widgetById } from "../../bar/widgets";
import { UndoButton } from "../themes-page/SectionHead";
import SettingRow from "../themes-page/SettingRow";
import type { Undo } from "../themes-page/useChanges";

const SAMPLE: Partial<Record<CapsuleId, number>> = { cpu: 18, memory: 62, ai: 64, battery: 82, volume: 60 };

function PercentagesPicture({ widget, on, bar }: { widget: CapsuleId; on: boolean; bar?: BarPreview }) {
  const { style, data } = presetStyle(bar?.display.preset);
  return (
    <span className="tp-pic tp-bar-pic tp-percent-pic" aria-hidden="true" style={style as CSSProperties} data-themed={data["data-skin"] ? true : undefined}>
      <i>
        <Icon name={widgetById(widget).icon} />
        {on && <span>{SAMPLE[widget] ?? 50}%</span>}
      </i>
    </span>
  );
}

/** One number widget's Percentages switch, in its dialog on the Widgets page. */
export default function PercentagesRow({ widget, shown, theme, bar, undo, onChange }: {
  widget: CapsuleId;
  shown: boolean;
  theme: Theme | null;
  bar?: BarPreview;
  undo?: Undo;
  onChange: (shown: boolean) => void;
}) {
  const line = useId();
  const never = theme?.capsuleValues === "hover";
  const text = never ? `${theme.name} shows no numbers in the bar.` : shown ? "The number shows beside the icon on every display." : "Just the icon on every display. Its panel keeps the number.";
  return (
    <SettingRow title="Percentages" line={<span id={line}>{text}</span>} picture={<PercentagesPicture widget={widget} on={shown && !never} bar={bar} />}>
      {undo && !never && <UndoButton undo={undo} />}
      <Switch label="Show percentages" checked={shown} disabled={never} describedBy={line} onChange={onChange} />
    </SettingRow>
  );
}
