import { useId } from "react";
import { useHost } from "../app/platform";
import Dropdown from "../app/Dropdown";
import { Switch } from "../app/controls";
import { FOLLOWS_FOCUS, followsFocus, pointerUnavailable } from "./mouse";
import { Card, PageHead, SettingRow, SettingRows } from "./PageParts";
import type { SetupProps } from "./SetupControls";
import { DESKTOP_KEYS, MAC_KEYS, moveKeyText } from "./moveKeys";
import { GESTURE_COMMANDS, gestureBindings, gestureLabel, isSwipe, type GestureBinding } from "./gestures";
import { NO_LAYOUT, chordCaps } from "./keyStyles";

function listClashes(names: string[]): string {
  return names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

function clashHelp(platform: string): string {
  if (platform === "macos") return "Turn them off in System Settings > Trackpad > More Gestures, or under Accessibility > Pointer Control > Trackpad Options for three-finger drag, or turn those swipes off here.";
  if (platform === "windows") return "Set them to Nothing in Settings > Bluetooth & devices > Touchpad, or turn those swipes off here.";
  return "Turn those swipes off here, or in your desktop's settings.";
}

function resizeHint(macos: boolean, value: string): string {
  if (value === "off") return "Off: drag windows by their title bar.";
  if (!macos && value === "alt-shift") return "Right-drag to resize from the nearest corner.";
  return "Right-drag, or add ⇧, to resize from the nearest corner.";
}

export default function MousePage({ snapshot, disabled, save, saveStatus }: SetupProps) {
  const { platform, wayland } = useHost();
  const macos = platform === "macos";
  const pointer = snapshot.tiling?.pointer;
  const value = macos ? pointer?.moveDragModifier ?? "control-option" : pointer?.desktopMoveDragModifier ?? "off";
  const refused = snapshot.status.moveDragRefused;
  const unsupported = platform === "linux" && wayland;
  const all = gestureBindings(snapshot.tiling, platform);
  const bindings = all.filter(({ chord }) => !isSwipe(chord));
  const swipes = all.filter(({ chord }) => isSwipe(chord));
  const wheelUnavailable = unsupported ? "Not available on Wayland yet. Bind the wheel to nimble commands in your compositor's own settings." : undefined;
  const moveUnavailable = unsupported ? "Not available on Wayland yet. Bind window moves in your compositor's own settings." : undefined;
  const swipesUnavailable = unsupported ? "Not available on Wayland yet. Bind swipes to nimble commands in your compositor's own settings." : snapshot.status.swipesUnavailable;
  const swipesOn = pointer?.swipes === true && !swipesUnavailable;
  const clashes = swipesOn ? snapshot.status.swipeClashes ?? [] : [];
  const followUnavailable = pointerUnavailable(snapshot.status);
  const follows = followUnavailable ? "off" : followsFocus(snapshot.tiling);
  const followId = useId();
  const followHint = followUnavailable ? undefined
    : disabled ? <span id={followId}>Fix the configuration first.</span>
    : FOLLOWS_FOCUS.find((choice) => choice.value === follows)?.hint;
  const follow = (next: string) => {
    const choice = FOLLOWS_FOCUS.find((option) => option.value === next)?.value;
    if (choice) void save((current) => ({ ...current, pointer: { ...current.pointer, followsFocus: choice } }));
  };
  const turnSwipes = (on: boolean) => {
    void save((current) => ({ ...current, pointer: { ...current.pointer, swipes: on } }));
  };
  const bindingList = (label: string, list: GestureBinding[]) => (
    <SettingRows label={label}>
      {list.map(({ chord, value }) => {
        const caps = chordCaps(chord, platform, NO_LAYOUT).join(" ");
        return (
          <SettingRow key={chord} as="li" title={caps}>
            {typeof value === "string" && GESTURE_COMMANDS.some((option) => option.value === value)
              ? <Dropdown label={`${caps} runs`} className="sm" options={GESTURE_COMMANDS} value={value} disabled={disabled} onChange={(next) => bind(chord, next)} />
              : <span className="ws-muted">{gestureLabel(value)}</span>}
          </SettingRow>
        );
      })}
    </SettingRows>
  );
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
        sub="Move and resize windows without reaching for the title bar, and choose how the pointer keeps up with the focus." />
      <Card id="ws-move-resize" title="Move and resize" note={macos ? "This Mac" : "Windows and Linux"}>
        <p className="ws-muted">{moveUnavailable ?? "Hold a key and drag anywhere in a window to move it."}</p>
        <SettingRows>
          <SettingRow title="Move key" hint={moveUnavailable ? undefined : resizeHint(macos, value)}>
            <Dropdown label="Move key" className="sm" options={macos ? MAC_KEYS : DESKTOP_KEYS} value={moveUnavailable ? "off" : value} disabled={disabled || !!moveUnavailable} onChange={choose} />
          </SettingRow>
        </SettingRows>
        {refused && !moveUnavailable && <p className="ws-warn" role="status">Another app holds {moveKeyText(pointer, macos)}-drag on this desktop, so it moves windows the desktop's way. Choose another key or free it in your desktop's settings.</p>}
        {value !== "off" && !moveUnavailable && <p className="ws-muted">A tiled window swaps, inserts or drops in a zone, as from its title bar. Hold the zone key too to drop it in a zone, or press Esc to put it back.</p>}
      </Card>
      <Card id="ws-wheel-buttons" title="Wheel and buttons" note={wheelUnavailable ? "Workspace bar only" : "Everywhere"}>
        <p className="ws-muted">{wheelUnavailable ?? "Hold a key and scroll, or press the middle, back or forward button, to run a command."}</p>
        {!wheelUnavailable && (bindings.length > 0 ? bindingList("Wheel and button bindings", bindings) : (
          <SettingRows>
            <SettingRow title="None yet" hint={'Add one under [tiling.gestures], such as "Alt+WheelDown" = "workspace-next".'} />
          </SettingRows>
        ))}
        <p className="ws-muted">Scroll over the Workspace bar's Workspaces to change Workspace on that display.</p>
      </Card>
      <Card id="ws-swipes" title="Swipes" note={macos ? "This Mac" : "Windows and Linux"}>
        <p className="ws-muted">{swipesUnavailable ?? "Content follows your fingers: swipe left to go to what is on the right."}</p>
        <SettingRows>
          <SettingRow title="Swipe with three and four fingers" hint={swipesUnavailable ? undefined : "A long swipe takes one step for each stretch."}>
            <Switch label="Swipe with three and four fingers" checked={swipesOn} disabled={disabled || !!swipesUnavailable} onChange={turnSwipes} />
          </SettingRow>
        </SettingRows>
        {swipesOn && bindingList("Swipe bindings", swipes)}
        {clashes.length > 0 && <p className="ws-warn" role="status">{macos ? "macOS" : platform === "windows" ? "Windows" : "Your desktop"} also runs {listClashes(clashes)} with the same fingers. {clashHelp(platform)}</p>}
      </Card>
      <Card id="ws-pointer" title="Pointer" note="Everywhere">
        <p className="ws-muted" id={followUnavailable ? followId : undefined}>{followUnavailable ?? "Bring the pointer to the window that takes the focus."}</p>
        <SettingRows>
          <SettingRow title="Move the pointer with focus" hint={followHint}>
            <Dropdown id="ws-follows-focus" label="Move the pointer with focus" className="sm" options={FOLLOWS_FOCUS.map(({ value, label }) => ({ value, label }))} value={follows}
              disabled={disabled || !!followUnavailable} describedBy={disabled || followUnavailable ? followId : undefined} onChange={follow} />
          </SettingRow>
        </SettingRows>
        {!followUnavailable && <p className="ws-muted">A click, the Workspace bar and a held button leave the pointer where it is, and it doesn’t move when it’s already over the window. It goes back to where it last left that window, or to the window’s centre.</p>}
      </Card>
    </div>
  );
}
