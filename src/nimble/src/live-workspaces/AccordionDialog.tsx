import { useState } from "react";
import { Segmented } from "../app/controls";
import Dialog from "../app/Dialog";
import { useHost } from "../app/platform";
import { RetileAnimation } from "./AnimationFields";
import { SAMPLE_WINDOWS, type SampleWindow } from "./accordionPreview";
import { besideDisplay } from "./map/layout";
import { scrollingFor, scrollingSettings } from "./scrolling";
import { NumberField, type SetupProps } from "./SetupControls";
import SpacingPreview from "./SpacingPreview";
import { allDisplays, DEFAULT_ACCORDION, effectiveGaps } from "./tiling";
import { resolveZones } from "./zones/settings";

export default function AccordionDialog({ snapshot, disabled, save, animates, onClose }: Omit<SetupProps, "saveStatus"> & { animates: boolean; onClose: () => void }) {
  const { platform } = useHost();
  const [front, setFront] = useState<SampleWindow>("2");
  const tiling = snapshot.tiling ?? {};
  const { displays } = snapshot.status;
  const known = allDisplays(displays, snapshot.status.knownDisplays);
  const shown = displays.find((display) => display.primary) ?? displays[0];
  const offset = tiling.accordionPadding ?? DEFAULT_ACCORDION;
  return (
    <Dialog title="Accordion" eyebrow="Layout and spacing" className="ws-dialogue wp-layout-dialog" onClose={onClose}
      footer={<button type="button" className="btn ink" onClick={onClose}>Done</button>}>
      <div className="dlg-body">
        <div className="wp-spacing-preview">
          <SpacingPreview display={shown} gaps={effectiveGaps(tiling, shown, known)} layout="accordion" offset={offset} front={front} platform={platform}
            scrolling={shown ? scrollingFor(tiling, shown, known) : scrollingSettings(tiling)} beside={besideDisplay(shown, displays)}
            zones={resolveZones({ workspace: null, display: shown?.id ?? null }, tiling, snapshot.workspaces, known).zones} />
          <Segmented<SampleWindow> label="Front sample window" size="sm" value={front} onChange={setFront}
            options={SAMPLE_WINDOWS.map((window) => ({ value: window, label: `Window ${window}` }))} />
        </div>
        <div className="wp-field">
          <span aria-hidden="true">Offset</span>
          <NumberField label="Accordion offset" hideLabel value={offset} disabled={disabled}
            onCommit={(value) => value !== null && void save((current) => ({ ...current, accordionPadding: value }))} />
          <small className="ws-muted">How much of the windows behind peeks out.</small>
        </div>
        {animates && <RetileAnimation tiling={tiling} disabled={disabled} save={save} />}
      </div>
    </Dialog>
  );
}
