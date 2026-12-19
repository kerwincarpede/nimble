import { Segmented } from "../app/controls";
import { Icon } from "../app/icons";
import { FOLLOWS_FOCUS, followsFocus, pointerUnavailable } from "./mouse";
import { Card, PageHead } from "./PageParts";
import type { SetupProps } from "./SetupControls";
import type { FollowsFocus } from "./tiling";

export default function MousePage({ snapshot, disabled, save, saveStatus }: SetupProps) {
  const chosen = followsFocus(snapshot.tiling);
  const unavailable = pointerUnavailable(snapshot.status);
  const why = disabled ? "Fix the configuration first." : unavailable;
  const choose = (value: FollowsFocus) => void save((current) => ({ ...current, pointer: { ...current.pointer, followsFocus: value } }));
  return (
    <div className="wp-page">
      <PageHead title="Mouse and trackpad" scope="Everywhere" saveStatus={saveStatus}
        sub="Choose how the pointer keeps up with the focus while Nimble manages windows." />
      <Card id="ws-pointer" title="Pointer">
        <div className="wp-field"><span>Move the pointer with focus</span>
          <Segmented<FollowsFocus> id="ws-follows-focus" label="Move the pointer with focus" size="sm" value={chosen} onChange={choose}
            options={FOLLOWS_FOCUS.map(({ value, label }) => ({ value, label, disabled: why }))} />
          <small className="ws-muted">{FOLLOWS_FOCUS.find((choice) => choice.value === chosen)?.hint}</small>
        </div>
        {unavailable && <p className="notice info" role="note"><Icon name="info" /><span>{unavailable}</span></p>}
        <p className="ws-muted">A click, the Workspace bar and a held button leave the pointer where it is, and it doesn’t move when it’s already over the window. It goes back to where it last left that window, or to the window’s centre.</p>
      </Card>
    </div>
  );
}
