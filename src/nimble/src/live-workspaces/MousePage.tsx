import { Segmented, Switch } from "../app/controls";
import { Icon } from "../app/icons";
import { useHost, waylandKeys } from "../app/platform";
import { useToast } from "../app/toast";
import { DEFAULT_FOCUS_DELAY, desktopFocusSetting, FOLLOWS_FOCUS, focusDelay, focusFollows, followsFocus, MAX_FOCUS_DELAY, pointerUnavailable } from "./mouse";
import { Card, PageHead } from "./PageParts";
import { NumberField, type SetupProps } from "./SetupControls";
import type { FollowsFocus, TilingSettings } from "./tiling";

type Pointer = NonNullable<TilingSettings["pointer"]>;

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

export default function MousePage({ snapshot, disabled, save, saveStatus }: SetupProps) {
  const host = useHost();
  const chosen = followsFocus(snapshot.tiling);
  const unavailable = pointerUnavailable(snapshot.status);
  const why = disabled ? "Fix the configuration first." : unavailable;
  const setPointer = (change: Pointer) => void save((current) => ({ ...current, pointer: { ...current.pointer, ...change } }));
  const choose = (value: FollowsFocus) => setPointer({ followsFocus: value });
  const follows = focusFollows(snapshot.tiling);
  return (
    <div className="wp-page">
      <PageHead title="Mouse and trackpad" scope="Everywhere" saveStatus={saveStatus}
        sub="Choose how the pointer and the focus keep up with each other while Nimble manages windows." />
      <Card id="ws-pointer" title="Pointer">
        <div className="wp-field"><span>Move the pointer with focus</span>
          <Segmented<FollowsFocus> id="ws-follows-focus" label="Move the pointer with focus" size="sm" value={chosen} onChange={choose}
            options={FOLLOWS_FOCUS.map(({ value, label }) => ({ value, label, disabled: why }))} />
          <small className="ws-muted">{FOLLOWS_FOCUS.find((choice) => choice.value === chosen)?.hint}</small>
        </div>
        {unavailable && <p className="notice info" role="note"><Icon name="info" /><span>{unavailable}</span></p>}
        <p className="ws-muted">A click, the Workspace bar and a held button leave the pointer where it is, and it doesn’t move when it’s already over the window. It goes back to where it last left that window, or to the window’s centre.</p>
        {waylandKeys(host) ? <DesktopFocus /> : <>
          <div className="ws-toggle"><Switch label="Focus follows the pointer" checked={follows} disabled={disabled}
            onChange={(on) => setPointer({ focusFollows: on })} /><span aria-hidden="true">Focus follows the pointer</span></div>
          {follows && <div className="wp-field"><span aria-hidden="true">Wait before focusing</span>
            <NumberField label="Wait before focusing" hideLabel unit="ms" max={MAX_FOCUS_DELAY} placeholder={DEFAULT_FOCUS_DELAY}
              value={focusDelay(snapshot.tiling)} disabled={disabled}
              onCommit={(delay) => setPointer({ delay: delay ?? DEFAULT_FOCUS_DELAY })} /></div>}
          <small className="ws-muted">The window the pointer moves into takes focus after the wait. Focus stays put while you type or hold a button, over the desktop or a gap, and over a window another one partly covers or that runs off its display.</small>
        </>}
      </Card>
    </div>
  );
}
