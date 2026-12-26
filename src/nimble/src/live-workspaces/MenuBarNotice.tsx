import { useState } from "react";
import { Icon } from "../app/icons";
import { hasMenuBar, useHost } from "../app/platform";
import type { BarDisplayStatus, BarSettingsRequest, BarSettingsStatus } from "../bar/api";

const LEAST_MENU_BAR = 22;

function reachesTop({ bars, using }: BarDisplayStatus) {
  return bars.length ? bars.some(({ frame: [, top] }) => top < LEAST_MENU_BAR) : using.side !== "bottom";
}

export default function MenuBarNotice({ status, save, onChanged }: {
  status: BarSettingsStatus;
  save: (request: BarSettingsRequest) => Promise<BarSettingsStatus | null>;
  onChanged: () => void;
}) {
  const host = useHost();
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState(false);
  const covered = status.enabled && !status.menuBarAutoHide && status.displays.some(reachesTop);
  if (!hasMenuBar(host) || (!covered && (status.enabled || !status.menuBarHiddenByNimble))) return null;
  const set = async (hideMenuBar: boolean) => {
    if (busy) return;
    setBusy(true);
    const done = await save({ hideMenuBar });
    setBusy(false);
    setRefused(!done);
    if (done) onChanged();
  };
  return (
    <p className="notice info">
      <Icon name="info" />
      {refused ? <>
        <span>macOS didn’t change the menu bar. In System Settings, set <b>Automatically hide and show the menu bar</b> to <b>{covered ? "Always" : "Never"}</b>.</span>
        <button type="button" className="btn sm" onClick={() => void save({ openMenuBarSettings: true })}>Open System Settings</button>
      </> : covered ? <>
        <span><b>The menu bar covers the Workspace bar.</b> Hide it to make room. It still appears when you move the pointer to the top of the screen.</span>
        <button type="button" className="btn sm ink" aria-disabled={busy || undefined} onClick={() => void set(true)}>Hide the menu bar</button>
      </> : <>
        <span><b>The menu bar is still hidden.</b> Nimble hid it to make room for the Workspace bar.</span>
        <button type="button" className="btn sm" aria-disabled={busy || undefined} onClick={() => void set(false)}>Show the menu bar</button>
      </>}
    </p>
  );
}
