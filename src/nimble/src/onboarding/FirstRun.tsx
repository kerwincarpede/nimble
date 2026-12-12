import { useEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from "react";
import Dialog from "../app/Dialog";
import FileText from "../app/FileText";
import { gnomeExtension, type GnomeExtensionState } from "../app/gnomeExtension";
import { Icon } from "../app/icons";
import NimbleLogo from "../app/NimbleLogo";
import { useHost, waylandKeys } from "../app/platform";
import { moveRadio } from "../app/radioGroup";
import type { View } from "../app/Toolbar";
import { triggerPhrase } from "../leader/triggers";
import { useLeaders } from "../leader/useLeaders";
import type { WorkspaceSnapshot } from "../live-workspaces/api";
import { ModifierSelect, StyleCards, StyleNotes } from "../live-workspaces/ChangeStyle";
import DemoDesktop from "../live-workspaces/DemoDesktop";
import { Caps } from "../live-workspaces/KeyCaps";
import KeySheet from "../live-workspaces/KeySheet";
import StylePreview, { DirectionKeys } from "../live-workspaces/StylePreview";
import {
  currentStyle, defaultModifier, HYPER, joinChord, modifierCaps, modifiersFor, moveModifier, planStyle, STYLE_NAMES, TILING_STYLES,
  type StyleContext, type StyleId,
} from "../live-workspaces/keyStyles";
import { startDemo, useDemo } from "../live-workspaces/useDemo";
import { useReadKeyLayout } from "../live-workspaces/useKeyLayout";
import { useWorkspaceSnapshot } from "../live-workspaces/useWorkspaceSnapshot";
import type { KeyLayout } from "../runtime/types";
import { workspace, type Displays, type InstalledApp } from "../workspace/api";
import { useInstalledApps } from "../workspace/apps";
import NewWorkspace from "../workspace/NewWorkspace";
import { useWorkspaces } from "../workspace/useWorkspaces";
import AppsStep from "./AppsStep";
import { dismissSetup, resumeAtDone, tilesLater } from "./dismissed";
import Done from "./Done";
import PermissionsDialog from "./PermissionsDialog";
import { applySetup, leaderChoices, nameProblem, NUMBERED, sameApp, startingDraft, suggestLetters, type SetupDraft } from "./setup";
import { setupSteps, SKIP_NOTES, STEP_LABELS, type Route, type StepId } from "./steps";
import { neededFor, useNeeds } from "./useNeeds";
import "../live-workspaces/keyStyles.css";
import "./onboarding.css";

interface Props {
  resume?: boolean;
  onDone: (next: View) => void;
}

export default function FirstRun({ resume = false, onDone }: Props) {
  const host = useHost();
  const { snapshot, error, reload } = useWorkspaceSnapshot();
  const layout = useReadKeyLayout();
  const leaders = useLeaders();
  const [extension, setExtension] = useState<GnomeExtensionState | null>(null);
  useEffect(() => {
    gnomeExtension().catch((): GnomeExtensionState => ({ state: "notNeeded" })).then(setExtension, () => {});
  }, []);
  if (!layout || !extension || !leaders.config || (!snapshot && !error)) return null;
  return <Setup key={host.platform} resume={resume} onDone={onDone} snapshot={snapshot} reload={reload} layout={layout} extension={extension} />;
}

function cannotMove(snapshot: WorkspaceSnapshot | null, extension: GnomeExtensionState): boolean {
  if (extension.state === "unsupported") return true;
  return extension.state === "notNeeded" && (!snapshot || snapshot.status.ownership === "unsupported");
}

function Setup({ resume, onDone, snapshot, reload, layout, extension }: {
  resume: boolean;
  onDone: (next: View) => void;
  snapshot: WorkspaceSnapshot | null;
  reload: () => Promise<void>;
  layout: KeyLayout;
  extension: GnomeExtensionState;
}) {
  const host = useHost();
  const { platform } = host;
  const portal = waylandKeys(host);
  const { config, status, save } = useLeaders();
  const { profiles, change } = useWorkspaces();
  const installed = useInstalledApps();
  const limited = cannotMove(snapshot, extension);
  const choices = leaderChoices(platform, portal, status);
  const fresh = () => startingDraft(platform, layout, limited, snapshot?.workspaces.map(({ name }) => name) ?? [],
    config?.leaders[0]?.trigger.key ? config.leaders[0].trigger : choices[0] ?? null);
  const [draft, setDraft] = useState<SetupDraft>(fresh);
  const [route, setRoute] = useState<Route>(resume ? "quick" : "welcome");
  const [step, setStep] = useState<StepId>("done");
  const [direction, setDirection] = useState(1);
  const [running, setRunning] = useState<InstalledApp[]>([]);
  const [displays, setDisplays] = useState<Displays | null>(null);
  const [applied, setApplied] = useState(resume);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [allowing, setAllowing] = useState(false);
  const [sheet, setSheet] = useState(false);
  const [capturing, setCapturing] = useState(false);
  const title = useRef<HTMLHeadingElement>(null);
  const moved = useRef(false);
  const chosenRunning = useRef(false);

  useEffect(() => {
    workspace({ kind: "displays" }).then(setDisplays).catch(() => {});
  }, []);
  useEffect(() => {
    if (!installed) return;
    let gone = false;
    workspace({ kind: "openWindows" }).then(({ windows }) => {
      if (gone) return;
      const open = installed.filter((app) => windows.some((window) => JSON.stringify(window.app) === JSON.stringify(app.app) || window.appName === app.name));
      setRunning(open.filter((app, index) => open.findIndex((other) => sameApp(app, other)) === index).slice(0, 3));
    }).catch(() => {});
    return () => { gone = true; };
  }, [installed]);
  useEffect(() => {
    if (moved.current) title.current?.focus({ preventScroll: true });
  }, [step, route]);

  const tiling = applied ? tilesLater() || !!snapshot?.status.enabled || snapshot?.status.ownership === "manager" : !!draft.tile;
  const names = applied ? snapshot?.workspaces.map(({ name }) => name) ?? [] : draft.names.map((name, index) => name.trim() || String(index + 1));
  const context: StyleContext = {
    platform, layout, portal, workspaces: tiling ? names : [],
    leaderKeys: draft.trigger?.mode === "shortcut" ? [{ name: "Main", key: draft.trigger.key }] : [],
  };
  const savedContext = { ...context, leaderKeys: snapshot?.leaderKeys ?? [] };
  const saved = applied ? currentStyle(snapshot?.tiling ?? null, savedContext) : null;
  const choice = applied ? saved : draft.style === "none" ? null : { style: draft.style, modifier: draft.modifier };
  const plan = choice ? planStyle(choice, applied ? savedContext : context, snapshot?.tiling ?? null, applied ? saved : currentStyle(snapshot?.tiling ?? null, savedContext)) : { bound: [], skipped: [], clashes: [] };
  const main = config?.leaders.find(({ trigger }) => trigger.key) ?? null;
  const wants = applied
    ? { tile: tiling, style: choice?.style ?? "none" as const, modifier: choice?.modifier ?? "Alt" as const, trigger: main?.trigger ?? null }
    : { tile: !!draft.tile, style: draft.style, modifier: draft.modifier, trigger: draft.trigger };
  const { needs, checked, check } = useNeeds(wants, applied);
  const expected = neededFor(wants, { platform, portal, gnome: extension.state !== "notNeeded" });
  const [asked, setAsked] = useState(false);
  const unmet = needs.some(({ state }) => state !== "allowed" && state !== "waiting") || needs.some(({ id, state }) => id === "shortcuts" && state === "waiting");
  if (applied && !resume && checked && !asked) {
    setAsked(true);
    if (unmet) setAllowing(true);
  }

  const steps = setupSteps(limited, draft.tile);
  const index = steps.indexOf(step);
  const go = (to: StepId) => {
    moved.current = true;
    setDirection(steps.indexOf(to) >= index ? 1 : -1);
    setProblem(null);
    if (to === "apps" && !chosenRunning.current && running.length) {
      chosenRunning.current = true;
      setDraft((old) => ({ ...old, apps: Object.keys(old.apps).length ? old.apps : suggestLetters({}, running) }));
    }
    if (to === "apps") setDraft((old) => (old.trigger ? old : { ...old, trigger: choices[0] ?? null }));
    setStep(to);
  };

  const finish = async (next: SetupDraft) => {
    if (busy || !config) return;
    setBusy(true);
    setProblem(null);
    try {
      await applySetup(next, { platform, layout, portal, leaders: config, saveLeaders: save });
      resumeAtDone();
      await reload();
      setApplied(true);
      setRoute((old) => (old === "welcome" ? "quick" : old));
      go("done");
    } catch (reason) {
      setProblem(String(reason).replace(/^Error: /, ""));
    } finally {
      setBusy(false);
    }
  };
  const leave = (next: View = tiling || !applied ? "live-workspaces" : "leaders") => {
    dismissSetup();
    if (!applied && config) void save(config);
    onDone(next);
  };
  const onward = (next: SetupDraft) => {
    const list = setupSteps(limited, next.tile);
    const to = list[list.indexOf(step) + 1];
    if (to === "done") void finish(next);
    else go(to);
  };
  const advance = () => {
    if (step === "done") return leave();
    if (step === "workspaces") {
      const wrong = nameProblem(draft.names);
      if (wrong) return setProblem(wrong);
    }
    onward(draft);
  };
  const skip = () => {
    const next: SetupDraft = { ...draft };
    if (step === "windows") Object.assign(next, { tile: null, style: "none" });
    if (step === "style") next.style = "none";
    if (step === "workspaces") next.names = snapshot?.workspaces.length ? snapshot.workspaces.map(({ name }) => name) : NUMBERED;
    if (step === "apps") Object.assign(next, { trigger: null, apps: {} });
    setDraft(next);
    onward(next);
  };
  const tile = (on: boolean) => setDraft((old) => {
    const style: StyleId = on ? (TILING_STYLES.some((id) => id === old.style) ? old.style : "nimble") : "snap";
    return { ...old, tile: on, style, modifier: defaultModifier(platform, layout, style) };
  });
  const pickStyle = (style: StyleId) => setDraft((old) => ({
    ...old, style,
    modifier: modifiersFor(platform, style).includes(old.modifier) && old.style !== "snap" && old.style !== "none" ? old.modifier : defaultModifier(platform, layout, style),
  }));
  const start = (next: Route) => {
    moved.current = true;
    if (next === "quick") {
      const quick = fresh();
      setDraft(quick);
      void finish(quick);
      return;
    }
    setRoute(next);
    setStep(steps[0]);
    if (steps[0] === "apps") go("apps");
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "Enter" || event.defaultPrevented || event.repeat || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const target = event.target as HTMLElement;
    if (route === "welcome" || busy || target.closest("summary, a, select, .try-keys") || target.closest('button:not([role="radio"])')) return;
    event.preventDefault();
    advance();
  };

  const heading = (text: string, sub?: string) => <div className="ob-heading"><h3 ref={title} tabIndex={-1}>{text}</h3>{sub && <p>{sub}</p>}</div>;
  let body: ReactNode;
  if (route === "welcome") body = <Welcome draft={draft} context={context} limited={limited} heading={heading} permissions={expected.length > 0} />;
  else if (step === "windows") {
    const demo = startDemo("nimble");
    const free = startDemo("none");
    const card = (on: boolean, name: string, text: string, picture: ReactNode) => (
      <button type="button" role="radio" aria-checked={draft.tile === on} tabIndex={draft.tile === on || (draft.tile === null && on) ? 0 : -1} aria-label={name} className="style-card ob-choice" onClick={() => tile(on)}>
        {picture}<span><b>{name}</b></span><small>{text}</small>
      </button>
    );
    body = <>
      {heading("How should windows open?", "You can change this later in Workspaces.")}
      <div className="ob-choices" role="radiogroup" aria-label="Windows" onKeyDown={moveRadio}>
        {card(true, "Tile my windows", "Nimble fits windows together as you open them. Switch between groups with Workspace keys.", <DemoDesktop {...demo} workspaces={NUMBERED} />)}
        {card(false, "Leave my windows alone", "Place windows yourself. Use Snap keys when you want to fit one to part of the screen.", <DemoDesktop {...free} workspaces={[]} />)}
      </div>
    </>;
  } else if (step === "style") {
    const styles: StyleId[] = draft.tile ? TILING_STYLES : ["snap", "none"];
    const sub = draft.style === "snap" ? "Windows stay where you put them until you press a key." : draft.style === "none" ? "Window management stays off."
      : draft.style === "scrolling" ? "One window sits in the centre. Its neighbours show at each side." : "Nimble fits every window on the screen, side by side.";
    body = <>
      <div className="ob-pair">{heading("Choose a key style", sub)}{choice && <ModifierSelect choice={choice} context={context} onChange={(modifier) => setDraft({ ...draft, modifier })} />}</div>
      <StyleCards styles={styles} value={draft.style} defaultStyle={draft.tile ? "nimble" : undefined} onChange={pickStyle} />
      {choice ? <>
        <StyleNotes choice={choice} context={context} />
        <StylePreview key={choice.style} choice={choice} plan={plan} context={context} live={!sheet} onAllKeys={() => setSheet(true)} />
      </> : <p className="notice info" role="note"><Icon name="info" /><span>You can still use a leader key to open apps.</span></p>}
    </>;
  } else if (step === "workspaces") {
    const count = draft.names.length;
    const rename = (at: number, name: string) => {
      setProblem(null);
      setDraft({ ...draft, names: draft.names.map((old, index) => (index === at ? name : old)) });
    };
    body = <>
      <div className="ob-pair">{heading("Name your Workspaces", "Group windows by project. Keep the numbers or type a name.")}
        <div className="ob-count">
          <button type="button" className="btn" aria-label="Remove a Workspace" disabled={count === 1} onClick={() => setDraft({ ...draft, names: draft.names.slice(0, -1) })}>−</button>
          <b role="status" aria-label={`${count} Workspaces`}>{count}</b>
          <button type="button" className="btn" aria-label="Add a Workspace" disabled={count >= 9} onClick={() => setDraft({ ...draft, names: [...draft.names, String(count + 1)] })}>+</button>
        </div></div>
      <ol className="ob-names">{draft.names.map((name, at) => {
        const key = choice && joinChord(choice.modifier, String(at + 1));
        const works = key && plan.bound.some(({ chord, own }) => chord === key && !own);
        return (
          <li key={at}><span className="ob-number" style={{ background: `var(--c${(at % 6) + 1})` }} aria-hidden="true">{at + 1}</span>
            <input aria-label={`Workspace ${at + 1}`} maxLength={32} value={name} placeholder={String(at + 1)} onChange={(event) => rename(at, event.target.value)} />
            {key && (works ? <Caps size="xs" caps={[...modifierCaps(choice.modifier, platform, choice.modifier === HYPER), String(at + 1)]} /> : <span className="pill warn">Skipped</span>)}
          </li>
        );
      })}</ol>
      {choice ? <p className="ob-small"><Caps size="xs" caps={[...modifierCaps(moveModifier(choice, platform), platform, choice.modifier === HYPER), "1"]} /> sends the focused window to the first Workspace and follows it.</p>
        : <p className="ob-small">Switch between them in the Workspace bar.</p>}
    </>;
  } else if (step === "apps") {
    body = <>
      {heading("Leader and apps", "Open the Main menu with your leader, then press a letter to open an app.")}
      <AppsStep trigger={draft.trigger} apps={draft.apps} installed={installed} running={running} choices={choices} status={status}
        onTrigger={(trigger) => setDraft({ ...draft, trigger })} onApps={(apps) => setDraft({ ...draft, apps })} />
    </>;
  } else {
    body = <Done heading={heading} tiling={tiling} choice={choice} plan={plan} context={savedContext} main={main} needs={checked ? needs : []} onReview={() => setAllowing(true)} onBench={() => setCapturing(true)} />;
  }

  const rail = route === "custom" && (
    <ol className="ob-steps" aria-label={`Step ${index + 1} of ${steps.length}: ${STEP_LABELS[step]}`}>
      {steps.map((id, at) => {
        const state = id === step ? "current" : at < index ? "done" : "next";
        const inner = <><span className="ob-dot" aria-hidden="true">{state === "done" ? <Icon name="check" /> : at + 1}</span><span className="ob-label">{STEP_LABELS[id]}</span>
          <span className="visually-hidden">{state === "current" ? ", current step" : state === "done" ? ", completed" : ", not yet"}</span></>;
        return <li key={id} className={`ob-step ${state}`}>{state === "done" && step !== "done" ? <button type="button" onClick={() => go(id)}>{inner}</button> : <span aria-current={state === "current" ? "step" : undefined}>{inner}</span>}</li>;
      })}
    </ol>
  );
  const enter = <kbd className="kc xs" aria-hidden="true">{platform === "macos" ? "↩" : "Enter"}</kbd>;
  const footer = route === "welcome" ? <>
    <span className="ob-skip"><button type="button" className="btn ghost" disabled={busy} onClick={() => leave()}>Skip setup</button><small>Leaves everything off.</small></span>
    <button type="button" className="btn" disabled={busy} onClick={() => start("custom")}>Set it up my way <small>{limited ? "2 short steps" : "Up to 5 short steps"}</small></button>
    <button type="button" className="btn ink" data-autofocus disabled={busy} onClick={() => start("quick")}>Quick start <Icon name="follow" /></button>
  </> : step === "done" ? <>
    <button type="button" className="btn ghost" onClick={() => setSheet(true)}>See all keys</button>
    <button type="button" className="btn ink" onClick={() => leave()}>{tiling ? "Go to Workspaces" : "Open Nimble"} {enter}</button>
  </> : <>
    <button type="button" className="btn ghost" disabled={busy} onClick={() => (index ? go(steps[index - 1]) : setRoute("welcome"))}><Icon name="back" />Back</button>
    <span className="ob-skip"><button type="button" className="btn ghost" disabled={busy} onClick={() => leave()}>Skip setup</button></span>
    <small className="ob-skip-note">{SKIP_NOTES[step]}</small>
    <button type="button" className="btn ghost" disabled={busy} onClick={skip}>Skip this step</button>
    <button type="button" className="btn ink" disabled={busy || (step === "apps" && !draft.trigger)} onClick={advance}>{steps[index + 1] === "done" ? "Finish" : "Continue"} {enter}</button>
  </>;

  return (
    <>
      <Dialog title="Set up Nimble" className="ob" onClose={() => leave()} scrimCloses={false} below={rail} footer={footer} onKeyDown={onKeyDown}>
        <div className="dlg-body ob-body">
          <div key={`${route} ${step}`} className="ob-pane" style={{ "--from": `${direction * 18}px` } as CSSProperties}>
            {body}
            {problem && <p className="msg bad" role="alert"><FileText text={problem} /></p>}
          </div>
        </div>
      </Dialog>
      {allowing && <PermissionsDialog needs={needs} onCheck={check} onClose={() => setAllowing(false)} />}
      {sheet && <KeySheet bound={plan.bound} leaders={applied ? config?.leaders ?? [] : []} platform={platform} layout={layout} modifier={choice?.modifier}
        note={choice ? `${STYLE_NAMES[choice.style]} · ${modifierCaps(choice.modifier, platform, choice.modifier === HYPER).join(" ")}` : undefined} onClose={() => setSheet(false)} />}
      {capturing && <NewWorkspace profiles={profiles} displays={displays} start="capture" onClose={() => setCapturing(false)} onCreate={(profile) => {
        change((list) => [...list, profile]);
        setCapturing(false);
        leave("workspaces");
      }} />}
    </>
  );
}

function Welcome({ draft, context, limited, heading, permissions }: {
  draft: SetupDraft;
  context: StyleContext;
  limited: boolean;
  heading: (title: string, text?: string) => ReactNode;
  permissions: boolean;
}) {
  const { platform } = context;
  const choice = { style: draft.style, modifier: draft.modifier };
  const plan = planStyle(choice, context);
  const { state, press } = useDemo(draft.style, plan.bound, context.workspaces, !limited);
  const count = context.workspaces.length;
  return (
    <div className="ob-welcome">
      <div className="ob-intro">
        <NimbleLogo size={56} enter />
        {heading("Welcome to Nimble", limited ? "Open your apps, folders and websites with a few keys." : "Keep windows side by side, switch between projects and open apps with a few keys.")}
        <ul className="ob-list">
          {limited ? <li><Icon name="info" /><span>This desktop doesn’t let apps move windows, so setup covers opening apps.</span></li> : <>
            <li><Icon name="tiles" /><span>{count === 4 ? "Four" : count} Workspace{count === 1 ? "" : "s"} with the Tiles layout</span></li>
            <li><Icon name="key" /><span>Nimble keys with <Caps size="xs" caps={modifierCaps(draft.modifier, platform)} />{platform === "macos" && draft.modifier === "Alt" && " Option"}</span></li>
          </>}
          {draft.trigger && <li><Icon name="menu" /><span><kbd className="kc xs">{triggerPhrase(draft.trigger, platform)}</kbd> for your menu</span></li>}
        </ul>
        {!limited && <StyleNotes choice={choice} context={context} />}
        <small>{permissions ? "Quick start sets all of this, then shows what to allow." : "Quick start sets all of this in one click."}</small>
      </div>
      <div className="ob-stage">
        <DemoDesktop {...state} workspaces={context.workspaces} />
        {limited ? <p>Open an app with your leader, then one letter.</p> : <>
          <DirectionKeys choice={choice} plan={plan} context={context} pressed={state.pressed} onPress={press} />
          <small role="status">{state.said || "Click a letter, or press it, to move between windows."}</small>
        </>}
      </div>
    </div>
  );
}
