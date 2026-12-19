import { useHost } from "../app/platform";
import Dropdown from "../app/Dropdown";
import { Card, PageHead } from "./PageParts";
import type { SetupProps } from "./SetupControls";
import { DESKTOP_KEYS, MAC_KEYS, moveKeyText } from "./moveKeys";

function resizeHint(macos: boolean, value: string): string {
  if (value === "off") return "Turn on a key to move a window from anywhere inside it.";
  if (!macos && value === "alt-shift") return "Hold it and drag anywhere in a window to move it. Right-drag to resize it from the nearest corner.";
  return "Hold it and drag anywhere in a window to move it. Right-drag, or add ⇧, to resize it from the nearest corner.";
}

export default function MousePage({ snapshot, disabled, save, saveStatus }: SetupProps) {
  const { platform, wayland } = useHost();
  const macos = platform === "macos";
  const pointer = snapshot.tiling?.pointer;
  const value = macos ? pointer?.moveDragModifier ?? "control-option" : pointer?.desktopMoveDragModifier ?? "off";
  const refused = snapshot.status.moveDragRefused;
  const unsupported = platform === "linux" && wayland;
  const choose = (next: string) => {
    void save((current) => {
      const pointer = { ...current.pointer };
      if (macos) {
        const key = MAC_KEYS.find((option) => option.value === next)?.value;
        if (!key) return current;
        pointer.moveDragModifier = key;
      } else {
        const key = DESKTOP_KEYS.find((option) => option.value === next)?.value;
        if (!key) return current;
        pointer.desktopMoveDragModifier = key;
      }
      return { ...current, pointer };
    });
  };
  return (
    <div className="wp-page">
      <PageHead title="Mouse and trackpad" scope="Everywhere" saveStatus={saveStatus}
        sub="Move and resize windows without reaching for the title bar." />
      <Card id="ws-move-resize" title="Move and resize" note={macos ? "This Mac" : "Windows and Linux"}>
        <Dropdown label="Move key" className="sm" options={macos ? MAC_KEYS : DESKTOP_KEYS} value={value} disabled={disabled || unsupported} onChange={choose} />
        <p className="ws-muted">{unsupported ? "Not available on Wayland yet. Bind window moves in your compositor's own settings." : resizeHint(macos, value)}</p>
        {value !== "off" && <p className="ws-muted">A tiled window swaps, inserts or drops in a zone, as from its title bar. Hold the zone key too to drop it in a zone, or press Esc to put it back.</p>}
        {refused && !unsupported && <p className="ws-warn" role="status">Another app holds {moveKeyText(pointer, macos)}-drag on this desktop, so it moves windows the desktop's way. Choose another key or free it in your desktop's settings.</p>}
      </Card>
    </div>
  );
}
