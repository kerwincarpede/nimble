import { useHost, waylandKeys } from "../app/platform";
import Dropdown from "../app/Dropdown";
import { Segmented, Switch } from "../app/controls";
import { useToast } from "../app/toast";
import { DEFAULT_FOCUS_DELAY, desktopFocusSetting, FOLLOWS_FOCUS, focusDelay, focusFollows, followsFocus, MAX_FOCUS_DELAY, pointerUnavailable } from "./mouse";
import { Card, PageHead } from "./PageParts";
import { NumberField, type SetupProps } from "./SetupControls";
import { DESKTOP_KEYS, MAC_KEYS, moveKeyText } from "./moveKeys";
import { GESTURE_COMMANDS, gestureBindings, gestureLabel, isSwipe, type GestureBinding } from "./gestures";
import { NO_LAYOUT, chordCaps } from "./keyStyles";
import type { FollowsFocus, PointerSettings } from "./tiling";

function DesktopFocus() {
  const host = useHost();
  const toast = useToast();
  const { where, line } = desktopFocusSetting(host.compositor?.code);
  const copy = () => {
    const failed = () => toast("Couldn’t copy the line", "warn");
    if (!navigator.clipboard) return failed();
    void navigator.clipboard.writeText(line).then(() => toast("Line copied"), failed);
  };
  return <div className="wp-field"><span>Focus follows the pointer</span>
    <small className="ws-muted">Your desktop decides which window the pointer focuses. {where}</small>
    <div className="wp-copy-line"><code>{line}</code>
      <button type="button" className="btn sm" aria-label="Copy the desktop’s focus setting" onClick={copy}>Copy</button></div>
  </div>;
}

function listClashes(names: string[]): string {
  return names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

function clashHelp(platform: string): string {
  if (platform === "macos") return "Turn them off in System Settings > Trackpad > More Gestures, or under Accessibility > Pointer Control > Trackpad Options for three-finger drag, or turn those swipes off here.";
  if (platform === "windows") return "Set them to Nothing in Settings > Bluetooth & devices > Touchpad, or turn those swipes off here.";
  return "Turn those swipes off here, or in your desktop's settings.";
}

function resizeHint(macos: boolean, value: string): string {
  if (value === "off") return "Turn on a key to move a window from anywhere inside it.";
  if (!macos && value === "alt-shift") return "Hold it and drag anywhere in a window to move it. Right-drag to resize it from the nearest corner.";
  return "Hold it and drag anywhere in a window to move it. Right-drag, or add ⇧, to resize it from the nearest corner.";
}

export default function MousePage({ snapshot, disabled, save, saveStatus }: SetupProps) {
  const host = useHost();
  const { platform, wayland } = host;
  const macos = platform === "macos";
  const pointer = snapshot.tiling?.pointer;
  const value = macos ? pointer?.moveDragModifier ?? "control-option" : pointer?.desktopMoveDragModifier ?? "off";
  const refused = snapshot.status.moveDragRefused;
  const unsupported = platform === "linux" && wayland;
  const all = gestureBindings(snapshot.tiling, platform);
  const bindings = all.filter(({ chord }) => !isSwipe(chord));
  const swipes = all.filter(({ chord }) => isSwipe(chord));
  const swipesOn = pointer?.swipes === true;
  const swipesUnavailable = unsupported ? "Not available on Wayland yet. Bind swipes to nimble commands in your compositor's own settings." : snapshot.status.swipesUnavailable;
  // A system that can't read swipes has none to clash.
  const clashes = swipesOn && !swipesUnavailable ? snapshot.status.swipeClashes ?? [] : [];
  const follows = followsFocus(snapshot.tiling);
  const followUnavailable = pointerUnavailable(snapshot.status);
  const followWhy = disabled ? "Fix the configuration first." : followUnavailable;
  const setPointer = (change: PointerSettings) => void save((current) => ({ ...current, pointer: { ...current.pointer, ...change } }));
  const follow = (next: FollowsFocus) => setPointer({ followsFocus: next });
  const hoverFocus = focusFollows(snapshot.tiling);
  const turnSwipes = (on: boolean) => setPointer({ swipes: on });
  const bindingList = (label: string, list: GestureBinding[], off: boolean) => (
    <ul className="ws-wheel-bindings" aria-label={label}>
      {list.map(({ chord, value }) => {
        const caps = chordCaps(chord, platform, NO_LAYOUT).join(" ");
        return (
          <li key={chord}>
            <span className="ws-wheel-chord">{caps}</span>
            {typeof value === "string" && GESTURE_COMMANDS.some((option) => option.value === value)
              ? <Dropdown label={`${caps} runs`} className="sm" options={GESTURE_COMMANDS} value={value} disabled={disabled || off} onChange={(next) => bind(chord, next)} />
              : <span className="ws-muted">{gestureLabel(value)}</span>}
          </li>
        );
      })}
    </ul>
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
        sub="Move and resize windows without reaching for the title bar, and choose how the pointer and the focus keep up with each other." />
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
        {bindings.length > 0 ? bindingList("Wheel and button bindings", bindings, unsupported) : <p className="ws-muted">None yet. Add one under [tiling.gestures], such as "Alt+WheelDown" = "workspace-next".</p>}
        <p className="ws-muted">Scroll over the Workspace bar's Workspaces to change Workspace on that display.</p>
      </Card>
      <Card id="ws-swipes" title="Swipes" note={macos ? "This Mac" : "Windows and Linux"}>
        <div className="ws-toggle"><Switch label="Swipe with three and four fingers" checked={swipesOn} disabled={disabled || unsupported}
          onChange={turnSwipes} /><span aria-hidden="true">Swipe with three and four fingers</span></div>
        <p className="ws-muted">{swipesUnavailable ?? "Content follows your fingers: swipe left to go to what is on the right. A long swipe takes one step for each stretch."}</p>
        {swipesOn && !unsupported && bindingList("Swipe bindings", swipes, false)}
        {clashes.length > 0 && <p className="ws-warn" role="status">{macos ? "macOS" : platform === "windows" ? "Windows" : "Your desktop"} also runs {listClashes(clashes)} with the same fingers. {clashHelp(platform)}</p>}
      </Card>
      <Card id="ws-pointer" title="Pointer" note="Everywhere">
        <div className="wp-field"><span>Move the pointer with focus</span>
          <Segmented<FollowsFocus> id="ws-follows-focus" label="Move the pointer with focus" size="sm" value={follows} onChange={follow}
            options={FOLLOWS_FOCUS.map(({ value, label }) => ({ value, label, disabled: followWhy }))} />
          <small className="ws-muted">{followUnavailable ?? FOLLOWS_FOCUS.find((choice) => choice.value === follows)?.hint}</small>
        </div>
        <p className="ws-muted">A click, the Workspace bar and a held button leave the pointer where it is, and it doesn’t move when it’s already over the window. It goes back to where it last left that window, or to the window’s centre.</p>
        {waylandKeys(host) ? <DesktopFocus /> : <>
          <div className="ws-toggle"><Switch label="Focus follows the pointer" checked={hoverFocus} disabled={disabled}
            onChange={(on) => setPointer({ focusFollows: on })} /><span aria-hidden="true">Focus follows the pointer</span></div>
          {hoverFocus && <div className="wp-field"><span aria-hidden="true">Wait before focusing</span>
            <NumberField label="Wait before focusing" hideLabel unit="ms" max={MAX_FOCUS_DELAY} placeholder={DEFAULT_FOCUS_DELAY}
              value={focusDelay(snapshot.tiling)} disabled={disabled}
              onCommit={(delay) => setPointer({ delay: delay ?? DEFAULT_FOCUS_DELAY })} /></div>}
          <small className="ws-muted">The window the pointer moves into takes focus after the wait. Focus stays put while you type or hold a button, over the desktop or a gap, and over a window another one partly covers or that runs off its display.</small>
        </>}
      </Card>
    </div>
  );
}
