import Dialog from "../app/Dialog";
import { RetileAnimation } from "./AnimationFields";
import type { SetupProps } from "./SetupControls";

export default function TilesDialog({ snapshot, disabled, save, onClose }: Omit<SetupProps, "saveStatus"> & { onClose: () => void }) {
  return (
    <Dialog title="Tiles" eyebrow="Layout and spacing" className="ws-dialogue wp-layout-dialog" onClose={onClose}
      footer={<button type="button" className="btn ink" onClick={onClose}>Done</button>}>
      <div className="dlg-body">
        <p className="ws-muted">Windows share the display side by side, or one above another in portrait. Their gaps are under Spacing.</p>
        <RetileAnimation tiling={snapshot.tiling ?? {}} disabled={disabled} save={save} />
      </div>
    </Dialog>
  );
}
