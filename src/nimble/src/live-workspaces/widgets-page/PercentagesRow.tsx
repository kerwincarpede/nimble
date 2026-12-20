import { useId } from "react";
import { Switch } from "../../app/controls";
import { Icon } from "../../app/icons";
import type { CapsuleId } from "../../bar/api";
import type { Theme } from "../../bar/themes/themes";
import { widgetById } from "../../bar/widgets";
import { UndoButton } from "../themes-page/SectionHead";
import SettingRow from "../themes-page/SettingRow";
import type { Undo } from "../themes-page/useChanges";

const SAMPLE: Partial<Record<CapsuleId, number>> = { cpu: 18, memory: 62, ai: 64, battery: 82, volume: 60 };
const MEASURES: Partial<Record<CapsuleId, string>> = {
  cpu: "CPU use", memory: "Memory use", ai: "What’s left on your accounts", battery: "The charge", volume: "The volume",
};

function PercentagesPicture({ widget, on }: { widget: CapsuleId; on: boolean }) {
  return (
    <span className="tp-pic wd-percent-pic" aria-hidden="true">
      <Icon name={widgetById(widget).icon} />
      {on && <span>{SAMPLE[widget] ?? 50}%</span>}
    </span>
  );
}

/** One number widget's Percentages switch, in its dialog on the Widgets page. */
export default function PercentagesRow({ widget, shown, theme, undo, onChange }: {
  widget: CapsuleId;
  shown: boolean;
  theme: Theme | null;
  undo?: Undo;
  onChange: (shown: boolean) => void;
}) {
  const line = useId();
  const never = theme?.capsuleValues === "hover";
  const { label } = widgetById(widget);
  const text = never ? `${theme.name} shows no numbers in the bar.` : shown ? `${MEASURES[widget] ?? label} shows as a percentage in the bar on every display.`
    : `${label} shows no number in the bar on any display. Its panel still does.`;
  return (
    <SettingRow title="Percentages" line={<span id={line}>{text}</span>} picture={<PercentagesPicture widget={widget} on={shown && !never} />}>
      {undo && !never && <UndoButton undo={undo} />}
      <Switch label="Show percentages" checked={shown} disabled={never} describedBy={line} onChange={onChange} />
    </SettingRow>
  );
}
