import { useHost } from "../app/platform";
import Dropdown from "../app/Dropdown";
import { Card, PageHead } from "./PageParts";
import type { SetupProps } from "./SetupControls";
import { DESKTOP_KEYS, MAC_KEYS, moveKeyText } from "./moveKeys";
import { GESTURE_COMMANDS, gestureBindings, gestureLabel } from "./gestures";
import { NO_LAYOUT, chordCaps } from "./keyStyles";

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
  const bindings = gestureBindings(snapshot.tiling, platform);
  const bind = (chord: string, command: string) => {
    void save((current) => ({ ...current, gestures: { ...current.gestures, [chord]: command } }));
  };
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
      <Card id="ws-wheel-buttons" title="Wheel and buttons" note={unsupported ? "Workspace bar only" : "Everywhere"}>
        <p className="ws-muted">{unsupported
          ? "Not available on Wayland yet. Bind the wheel to nimble commands in your compositor's own settings."
          : "Hold a key and scroll, or press the middle, back or forward button, to run a command. Anything else scrolls and clicks as usual."}</p>
        {bindings.length > 0 ? (
          <ul className="ws-wheel-bindings" aria-label="Wheel and button bindings">
            {bindings.map(({ chord, value }) => {
              const caps = chordCaps(chord, platform, NO_LAYOUT).join(" ");
              return (
                <li key={chord}>
                  <span className="ws-wheel-chord">{caps}</span>
                  {typeof value === "string" && GESTURE_COMMANDS.some((option) => option.value === value)
                    ? <Dropdown label={`${caps} runs`} className="sm" options={GESTURE_COMMANDS} value={value} disabled={disabled || unsupported} onChange={(next) => bind(chord, next)} />
                    : <span className="ws-muted">{gestureLabel(value)}</span>}
                </li>
              );
            })}
          </ul>
        ) : <p className="ws-muted">None yet. Add one under [tiling.gestures], such as "Alt+WheelDown" = "workspace-next".</p>}
        <p className="ws-muted">Scroll over the Workspace bar's Workspaces to change Workspace on that display.</p>
      </Card>
    </div>
  );
}
