import Dropdown from "../app/Dropdown";
import { useHost } from "../app/platform";
import type { SetupProps } from "./SetupControls";
import type { TilingSettings } from "./tiling";

const MAC_KEYS = [{ value: "command", label: "Command" }, { value: "shift", label: "Shift" }, { value: "control", label: "Control" }, { value: "off", label: "Off" }] as const;
const DESKTOP_KEYS = [{ value: "control", label: "Ctrl" }, { value: "shift", label: "Shift" }, { value: "off", label: "Off" }] as const;
const SAVED_ALT = { value: "alt", label: "Alt" } as const;

export default function ZoneDragKey({ tiling, disabled, save }: { tiling: TilingSettings; disabled: boolean; save: SetupProps["save"] }) {
  const macos = useHost().platform === "macos";
  const desktopKeys = tiling.desktopZoneDragModifier === "alt" ? [...DESKTOP_KEYS, SAVED_ALT] : DESKTOP_KEYS;
  const choose = (value: string) => {
    if (macos) {
      const key = MAC_KEYS.find((option) => option.value === value)?.value;
      if (key) void save((current) => ({ ...current, zoneDragModifier: key }));
    } else {
      const key = desktopKeys.find((option) => option.value === value)?.value;
      if (key) void save((current) => ({ ...current, desktopZoneDragModifier: key }));
    }
  };
  return (
    <div className="ws-zone-drag-key">
      <span>Hold while dragging</span>
      <Dropdown label="Hold while dragging" className="fit" disabled={disabled} options={[...(macos ? MAC_KEYS : desktopKeys)]}
        value={macos ? tiling.zoneDragModifier ?? "command" : tiling.desktopZoneDragModifier ?? "control"} onChange={choose} />
    </div>
  );
}
