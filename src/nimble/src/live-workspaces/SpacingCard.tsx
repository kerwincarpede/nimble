import { useHost } from "../app/platform";
import GapDiagram from "./GapDiagram";
import { Card } from "./PageParts";
import type { SetupProps } from "./SetupControls";
import { DEFAULT_INNER, DEFAULT_OUTER, innerAxes, outerSides, setDefaultGap, type Gaps, type TilingSettings } from "./tiling";

const BUILT_IN: Gaps = { horizontal: DEFAULT_INNER, vertical: DEFAULT_INNER, top: DEFAULT_OUTER, bottom: DEFAULT_OUTER, left: DEFAULT_OUTER, right: DEFAULT_OUTER };

export default function SpacingCard({ snapshot, disabled, save }: Omit<SetupProps, "saveStatus">) {
  const { platform } = useHost();
  const tiling: TilingSettings = snapshot.tiling ?? {};
  const main = snapshot.status.displays.find((display) => display.primary) ?? snapshot.status.displays[0];
  const values: Partial<Gaps> = {
    ...(tiling.inner === undefined ? {} : innerAxes(tiling.inner)),
    ...(tiling.outer === undefined ? {} : outerSides(tiling.outer)),
  };
  return (
    <Card id="ws-spacing" title="Spacing" note="Every display" className="wp-spacing-card">
      <GapDiagram name="Default" label="Default gaps, in points" values={values} shared={BUILT_IN} disabled={disabled}
        onCommit={(key, value) => void save((current) => setDefaultGap(current, key, value))} />
      <p className="ws-muted">In points. Grey numbers are Nimble’s defaults; type one to change it. A display can have its own under Displays.</p>
      {platform === "macos" && !!main?.systemBottomInset && <p className="ws-muted">
        macOS reserves {main.systemBottomInset} pt below the usable area on {main.name} in addition to your bottom gap.
        If you use a hidden Dock and the gap looks too large, try turning <strong>Automatically hide and show the Dock</strong> off and back on in <strong>System Settings → Desktop &amp; Dock</strong>.
      </p>}
    </Card>
  );
}
