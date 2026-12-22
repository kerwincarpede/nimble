import { useState, type ReactNode } from "react";
import { Icon } from "../app/icons";
import { useHost } from "../app/platform";
import type { BarSettingsRequest, BarSettingsStatus } from "../bar/api";
import { leader as request } from "../leader/api";
import { labelOf } from "../leader/keymap";
import LeaderCaps from "../leader/LeaderCaps";
import { keyCap } from "../leader/menuKeys";
import { triggerPhrase } from "../leader/triggers";
import type { Leader } from "../leader/types";
import Dialog from "../app/Dialog";
import DemoDesktop from "../live-workspaces/DemoDesktop";
import { Caps, SummaryRows } from "../live-workspaces/KeyCaps";
import MenuBarNotice from "../live-workspaces/MenuBarNotice";
import { DirectionKeys } from "../live-workspaces/StylePreview";
import { helpCaps, HYPER, keyCapText, modifierCaps, STYLE_NAMES, summaryRows, type BoundKey, type StyleChoice, type StyleContext, type StylePlan } from "../live-workspaces/keyStyles";
import { useDemo } from "../live-workspaces/useDemo";
import type { Need } from "./useNeeds";

function PressKeys({ keys, choice, context, pressed, onPress }: { keys: BoundKey[]; choice: StyleChoice; context: StyleContext; pressed: string | null; onPress: (key: BoundKey) => void }) {
  const { platform } = context;
  const held = modifierCaps(keys[0].chord.split("+").slice(0, -1).join("+"), platform, choice.modifier === HYPER);
  return (
    <div className="direction-keys">
      <Caps caps={held} />
      {keys.map((key) => {
        const cap = keyCapText(key.chord.split("+").pop() ?? "", platform);
        return <button key={key.chord} type="button" className={`kc sm${pressed === key.chord ? " press" : ""}`} aria-label={`${key.label}, ${held.join(" ")} ${cap}`} onClick={() => onPress(key)}>{cap}</button>;
      })}
    </div>
  );
}

function TryKeys({ choice, plan, context, main, onClose }: { choice: StyleChoice | null; plan: StylePlan; context: StyleContext; main: Leader | null; onClose: () => void }) {
  const { state, press } = useDemo(choice?.style ?? "none", plan.bound, context.workspaces, !!choice);
  const [problem, setProblem] = useState<string | null>(null);
  const go = plan.bound.filter(({ group, label, own }) => !own && group === "Workspaces" && label.startsWith("Go to ")).slice(0, 4);
  const next = plan.bound.filter(({ command, own }) => !own && command === "cycle-layout");
  const row = (name: string, keys: ReactNode) => <div className="key-row"><span>{name}</span>{keys}</div>;
  return (
    <Dialog title="Try your keys" className="try-keys" top onClose={onClose}
      footer={<><small>Press the real keys, or click them.</small><button type="button" className="btn ink" data-autofocus onClick={onClose}>Done</button></>}>
      <div className="dlg-body">
        {choice && <DemoDesktop {...state} workspaces={choice.style === "snap" ? [] : context.workspaces} labels={context.labels} />}
        {choice && <p role="status" className="try-said">{state.said || "These are sample windows. Yours stay where they are."}</p>}
        <div className="try-grid">
          {choice && row(choice.style === "snap" ? "Snap" : "Focus", <DirectionKeys choice={choice} plan={plan} context={context} pressed={state.pressed} onPress={press} />)}
          {choice && choice.style !== "snap" && row("Move", <DirectionKeys move choice={choice} plan={plan} context={context} pressed={state.pressed} onPress={press} />)}
          {choice && go.length > 0 && row("Workspace", <PressKeys keys={go} choice={choice} context={context} pressed={state.pressed} onPress={press} />)}
          {choice && next.length > 0 && row("Next layout", <PressKeys keys={next} choice={choice} context={context} pressed={state.pressed} onPress={press} />)}
          {main && row("Main menu", <button type="button" className="btn sm" aria-label={`Open the ${main.name} menu, ${triggerPhrase(main.trigger, context.platform)}`}
            onClick={() => void request({ kind: "open", leaderId: main.id }).catch((error: unknown) => setProblem(String(error)))}><LeaderCaps trigger={main.trigger} platform={context.platform} /></button>)}
        </div>
        {problem && <p className="msg bad" role="alert">{problem}</p>}
      </div>
    </Dialog>
  );
}

export default function Done({ heading, tiling, choice, plan, context, bar, onBar, onBarChanged, main, needs, onReview, onBench }: {
  heading: (title: string, text?: string) => ReactNode;
  tiling: boolean;
  choice: StyleChoice | null;
  plan: StylePlan;
  context: StyleContext;
  bar: BarSettingsStatus | null;
  onBar: (request: BarSettingsRequest) => Promise<BarSettingsStatus | null>;
  onBarChanged: () => void;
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
  const apps = main?.items ?? [];
  const help = helpCaps(plan.bound, platform, context.layout, choice?.modifier);
  const sub = tiling
    ? `${count} Workspace${count === 1 ? "" : "s"} · ${choice?.style === "scrolling" ? "Scrolling" : "Tiles"} layout · ${choice ? `${STYLE_NAMES[choice.style]} keys` : "No window keys"}`
    : choice?.style === "snap" ? "Snap keys are on. Nimble leaves other windows where you put them." : "Nimble leaves your windows where you put them.";
  return (
    <>
      {heading("You’re set", sub)}
      {off.length > 0 && <p className="notice warn" role="note">
        <span>{!finish ? "Some permissions are still off. Keys that need them won’t work yet." : off.some(({ state }) => state === "signIn") ? "Sign out and in again to finish." : "Restart Nimble to finish."}</span>
        <button type="button" className="btn sm" onClick={onReview}>Review</button></p>}
      {tiling && bar && <MenuBarNotice status={bar} save={onBar} onChanged={onBarChanged} />}
      {tiling && bar?.enabled && bar.menuBarHiddenByNimble && <p className="notice info"><Icon name="info" /><span><b>Your menu bar is hidden</b> to make room for the Workspace bar. Move the pointer to the top of the screen to see it.</span></p>}
      {choice || main ? (
        <div className="ob-summary">
          {main && <div className="key-row"><span>{apps.length ? "Open your apps" : "Open the Main menu"}</span><span className="ob-cuts"><LeaderCaps trigger={main.trigger} platform={platform} size="sm" />
            {apps.length > 0 && <><span>then</span>{apps.slice(0, 3).map((item) => <span key={item.key}><kbd className="kc sm">{keyCap(item.key, platform)}</kbd> {labelOf(item)}</span>)}{apps.length > 3 && <small>and {apps.length - 3} more</small>}</>}</span></div>}
          {choice && <SummaryRows rows={summaryRows(choice, plan.bound, context)} />}
        </div>
      ) : <p className="notice info" role="note"><span>No keys yet. Add keys in Workspaces or Leader Cuts.</span></p>}
      <div className="ob-pair">
        {help ? <span>Press <Caps caps={help} /> any time to see your keys.</span> : <span />}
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
