import { useState, type ReactNode } from "react";
import { Icon } from "../app/icons";
import { useHost } from "../app/platform";
import { leader as request } from "../leader/api";
import { labelOf } from "../leader/keymap";
import { keyCap } from "../leader/menuKeys";
import { triggerPhrase } from "../leader/triggers";
import type { Leader } from "../leader/types";
import Dialog from "../app/Dialog";
import DemoDesktop from "../live-workspaces/DemoDesktop";
import { Caps } from "../live-workspaces/KeyCaps";
import { DirectionKeys, KeyRows } from "../live-workspaces/StylePreview";
import { helpCaps, STYLE_NAMES, type StyleChoice, type StyleContext, type StylePlan } from "../live-workspaces/keyStyles";
import { useDemo } from "../live-workspaces/useDemo";
import type { Need } from "./useNeeds";

function TryKeys({ choice, plan, context, main, onClose }: { choice: StyleChoice | null; plan: StylePlan; context: StyleContext; main: Leader | null; onClose: () => void }) {
  const { state, press } = useDemo(choice?.style ?? "none", plan.bound, context.workspaces, !!choice);
  const [problem, setProblem] = useState<string | null>(null);
  return (
    <Dialog title="Try your keys" className="try-keys" top onClose={onClose}
      footer={<><small>Press the real keys, or click them.</small><button type="button" className="btn ink" data-autofocus onClick={onClose}>Done</button></>}>
      <div className="dlg-body">
        {choice && <><DemoDesktop {...state} workspaces={choice.style === "snap" ? [] : context.workspaces} />
          <p role="status" className="try-said">{state.said || "These are sample windows. Yours stay where they are."}</p>
          <div className="style-keys">
            <div className="key-row"><span>{choice.style === "snap" ? "Snap to a half" : "Focus a window"}</span><DirectionKeys choice={choice} plan={plan} context={context} pressed={state.pressed} onPress={press} /></div>
            <KeyRows choice={choice} plan={plan} context={context} />
          </div></>}
        {main && <div className="key-row"><span>Open the {main.name} menu</span>
          <button type="button" className="btn sm" onClick={() => void request({ kind: "open", leaderId: main.id }).catch((error: unknown) => setProblem(String(error)))}>{triggerPhrase(main.trigger, context.platform)}</button></div>}
        {problem && <p className="msg bad" role="alert">{problem}</p>}
      </div>
    </Dialog>
  );
}

export default function Done({ heading, tiling, choice, plan, context, main, needs, onReview, onBench }: {
  heading: (title: string, text?: string) => ReactNode;
  tiling: boolean;
  choice: StyleChoice | null;
  plan: StylePlan;
  context: StyleContext;
  main: Leader | null;
  needs: Need[];
  onReview: () => void;
  onBench: () => void;
}) {
  const { platform } = useHost();
  const [trying, setTrying] = useState(false);
  const count = context.workspaces.length;
  const off = needs.filter(({ state }) => state !== "allowed");
  const finish = off.every(({ state }) => state === "restart" || state === "signIn");
  const phrase = main ? triggerPhrase(main.trigger, platform) : "";
  const apps = main?.items ?? [];
  const sub = tiling
    ? `${count} Workspace${count === 1 ? "" : "s"} · ${choice?.style === "scrolling" ? "Scrolling" : "Tiles"} layout · ${choice ? `${STYLE_NAMES[choice.style]} keys` : "No window keys"}`
    : choice?.style === "snap" ? "Snap keys are on. Nimble leaves other windows where you put them." : "Nimble leaves your windows where you put them.";
  return (
    <>
      {heading("You’re set", sub)}
      {off.length > 0 && <p className="notice warn" role="note"><Icon name="warn" />
        <span>{!finish ? "Some permissions are still off. Keys that need them won’t work yet." : off.some(({ state }) => state === "signIn") ? "Sign out and in again to finish." : "Restart Nimble to finish."}</span>
        <button type="button" className="btn sm" onClick={onReview}>Review</button></p>}
      {choice || main ? (
        <div className="ob-summary">
          {main && <div className="key-row"><span>{apps.length ? "Open your apps" : "Open the Main menu"}</span><span className="ob-cuts"><kbd className="kc xs">{phrase}</kbd>
            {apps.length > 0 && <><span>then</span>{apps.slice(0, 3).map((item) => <span key={item.key}><kbd className="kc xs">{keyCap(item.key, platform)}</kbd> {labelOf(item)}</span>)}{apps.length > 3 && <small>and {apps.length - 3} more</small>}</>}</span></div>}
          {choice && <KeyRows choice={choice} plan={plan} context={context} />}
        </div>
      ) : <p className="notice info" role="note"><Icon name="info" /><span>No keys yet. Add keys in Workspaces or Leader Cuts.</span></p>}
      <div className="ob-pair">
        {choice ? <span>Press <Caps size="xs" caps={helpCaps(choice.modifier, platform)} /> any time to see your keys.</span> : <span />}
        {(choice || main) && <button type="button" className="btn" onClick={() => setTrying(true)}><Icon name="play" />Try it</button>}
      </div>
      <div className="ob-pair ob-next">
        <span><b>Next: save a Bench from what’s open</b><small>A Bench reopens your apps and puts their windows back.</small></span>
        <button type="button" className="btn" onClick={onBench}>Save a Bench…</button>
      </div>
      {trying && <TryKeys choice={choice} plan={plan} context={context} main={main} onClose={() => setTrying(false)} />}
    </>
  );
}
