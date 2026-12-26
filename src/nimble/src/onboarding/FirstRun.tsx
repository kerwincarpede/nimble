import { useEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from "react";
import { Switch } from "../app/controls";
import Dialog from "../app/Dialog";
import FileText from "../app/FileText";
import { gnomeExtension, type GnomeExtensionState } from "../app/gnomeExtension";
import { Icon } from "../app/icons";
import NimbleLogo from "../app/NimbleLogo";
import { hasMenuBar, showsBar, useHost, waylandKeys } from "../app/platform";
import { moveRadio } from "../app/radioGroup";
import type { View } from "../app/Toolbar";
import { barSettings, type BarSettingsRequest, type BarSettingsStatus } from "../bar/api";
import { hyperKeyCap } from "../leader/hyperOptions";
import LeaderCaps from "../leader/LeaderCaps";
import { useLeaders } from "../leader/useLeaders";
import type { WorkspaceSnapshot } from "../live-workspaces/api";
import { workspaceLabels } from "../live-workspaces/labels";
import { ModifierSelect, StyleCards, StyleNotes } from "../live-workspaces/ChangeStyle";
import DemoDesktop from "../live-workspaces/DemoDesktop";
import { Caps } from "../live-workspaces/KeyCaps";
import KeySheet from "../live-workspaces/KeySheet";
import StylePreview, { DirectionKeys } from "../live-workspaces/StylePreview";
import {
  currentStyle, DEFAULT_STYLE, defaultModifier, HYPER, joinChord, modifierCaps, modifiersFor, moveModifier, planStyle, STYLE_ABOUT, STYLE_NAMES, styleSummary, TILING_STYLES,
  type StyleContext, type StyleId,
} from "../live-workspaces/keyStyles";
import { startDemo, useDemo } from "../live-workspaces/useDemo";
import { useReadKeyLayout } from "../live-workspaces/useKeyLayout";
import { useWorkspaceSnapshot } from "../live-workspaces/useWorkspaceSnapshot";
import { runtime } from "../runtime/api";
import type { KeyLayout } from "../runtime/types";
import { workspace, type Displays, type InstalledApp } from "../workspace/api";
import { useInstalledApps } from "../workspace/apps";
import NewWorkspace from "../workspace/NewWorkspace";
import { useWorkspaces } from "../workspace/useWorkspaces";
import AppsStep from "./AppsStep";
import { dismissSetup, openInFrontNextTime, opensInFront, rememberSetupRoute, resumeAtDone, resumesWithSteps, setupDismissed, tilesLater } from "./dismissed";
import Done from "./Done";
import PermissionsDialog from "./PermissionsDialog";
import HelpImprove from "../statistics/HelpImprove";
import { advances } from "../statistics/advances";
import { useStatistics, type Statistics } from "../statistics/useStatistics";
import { applySetup, leaderChoices, mainLeader, nameProblem, NUMBERED, opens, sameApp, startingDraft, suggestLetters, type SetupDraft } from "./setup";
import { setupSteps, SKIP_NOTES, skipWorkspacesNote, STEP_LABELS, type Route, type StepId } from "./steps";
import { neededFor, unmet, useMacAccess, useNeeds } from "./useNeeds";
import { plural } from "../workspace/profile";
import "../live-workspaces/keyStyles.css";
import "./onboarding.css";

export type SetupStart = "new" | "resume" | "quick";

interface Props {
  start?: SetupStart;
  onDone: (next: View, keys?: boolean) => void;
  onSettled?: () => void;
}

const nothing = () => {};

export default function FirstRun({ start = "new", onDone, onSettled = nothing }: Props) {
  const host = useHost();
  const { snapshot, error, reload } = useWorkspaceSnapshot();
  const layout = useReadKeyLayout();
  const leaders = useLeaders();
  const statistics = useStatistics({ asking: true });
  const [extension, setExtension] = useState<GnomeExtensionState | null>(null);
  useEffect(() => {
    gnomeExtension().catch((): GnomeExtensionState => ({ state: "notNeeded" })).then(setExtension, () => {});
  }, []);
  const [bar, setBar] = useState<BarSettingsStatus | null>(null);
  const shows = showsBar(host);
  useEffect(() => {
    if (shows) barSettings().then(setBar, () => {});
  }, [shows]);
  if (!layout || !extension || !leaders.config || (!snapshot && !error) || (start === "resume" && !statistics.loaded)) return null;
  return <Setup key={host.platform} start={start} onDone={onDone} onSettled={onSettled} snapshot={snapshot} reload={reload} layout={layout} extension={extension} statistics={statistics} bar={shows ? bar : null} onBar={setBar} />;
}

function cannotMove(snapshot: WorkspaceSnapshot | null, extension: GnomeExtensionState): boolean {
  if (extension.state === "unsupported") return true;
  return extension.state === "notNeeded" && (!snapshot || snapshot.status.ownership === "unsupported");
}

function Setup({ start: from, onDone, onSettled, snapshot, reload, layout, extension, statistics, bar, onBar }: {
  start: SetupStart;
  onDone: (next: View, keys?: boolean) => void;
  onSettled: () => void;
  snapshot: WorkspaceSnapshot | null;
  reload: () => Promise<void>;
  layout: KeyLayout;
  extension: GnomeExtensionState;
  statistics: Statistics;
  bar: BarSettingsStatus | null;
  onBar: (status: BarSettingsStatus) => void;
}) {
  const resume = from === "resume";
  const host = useHost();
  const { platform } = host;
  const portal = waylandKeys(host);
  const { config, status, save } = useLeaders();
  const { profiles, change } = useWorkspaces();
  const installed = useInstalledApps();
  const limited = cannotMove(snapshot, extension);
  const choices = leaderChoices(platform, portal, status);
  const [applied, setApplied] = useState(resume);
  const main = mainLeader(config);
  const fresh = () => startingDraft(platform, layout, limited, snapshot?.workspaces.map(({ name }) => name) ?? [],
    main?.trigger.key ? main.trigger : choices[0] ?? null);
  const [draft, setDraft] = useState<SetupDraft>(fresh);
  const menu = (main?.items ?? []).filter((item) => !applied || !Object.values(draft.apps).some((app) => opens(item, app)));
  const [route, setRoute] = useState<Route>(resume ? (resumesWithSteps() ? "custom" : "quick") : "welcome");
  const [step, setStep] = useState<StepId>(statistics.status?.confirmed === false ? "statistics" : "done");
  const [direction, setDirection] = useState(1);
  const [running, setRunning] = useState<InstalledApp[] | null>(null);
  const [picked, setPicked] = useState<InstalledApp[]>([]);
  const [displays, setDisplays] = useState<Displays | null>(null);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [allowing, setAllowing] = useState(false);
  const [allowFirst, setAllowFirst] = useState(() => platform === "macos" && from === "new" && !setupDismissed());
  const access = useMacAccess(platform === "macos" && route === "welcome");
  const [sheet, setSheet] = useState(false);
  const [capturing, setCapturing] = useState(false);
  const title = useRef<HTMLHeadingElement>(null);
  const moved = useRef(false);
  const chosenRunning = useRef(false);

  useEffect(() => {
    if (!opensInFront()) return;
    openInFrontNextTime(false);
    runtime({ kind: "showWindow" }).catch(() => {});
  }, []);
  useEffect(() => {
    workspace({ kind: "displays" }).then(setDisplays).catch(() => {});
  }, []);
  useEffect(() => {
    if (!installed) return;
    let gone = false;
    workspace({ kind: "openWindows" }).then(({ available, windows }) => {
      if (gone || !available) return;
      const open = installed.filter((app) => windows.some((window) => JSON.stringify(window.app) === JSON.stringify(app.app) || window.appName === app.name));
      setRunning(open.filter((app, index) => open.findIndex((other) => sameApp(app, other)) === index).slice(0, 3));
    }).catch(() => {});
    return () => { gone = true; };
  }, [installed]);
  useEffect(() => {
    if (moved.current) title.current?.focus({ preventScroll: true });
  }, [step, route]);
  const arrived = step === "done" && route !== "welcome";
  useEffect(() => {
    if (arrived) onSettled();
  }, [arrived, onSettled]);

  const planned = route === "welcome" ? fresh() : draft;
  const tiling = applied ? tilesLater() || !!snapshot?.status.enabled || snapshot?.status.ownership === "manager" : !!planned.tile;
  const names = applied ? snapshot?.workspaces.map(({ name }) => name) ?? [] : planned.names.map((name, index) => name.trim() || String(index + 1));
  const hyperKey = status?.hyper?.key ? hyperKeyCap(status.hyper.key) : undefined;
  const context: StyleContext = {
    platform, layout, portal, hyperKey, workspaces: tiling ? names : [], labels: tiling ? workspaceLabels(applied ? snapshot?.workspaces ?? [] : names.map((name) => ({ name }))) : [],
    leaderKeys: planned.trigger?.mode === "shortcut" ? [{ name: "Main", key: planned.trigger.key }] : [],
  };
  const savedContext = { ...context, leaderKeys: snapshot?.leaderKeys ?? [] };
  const saved = applied ? currentStyle(snapshot?.tiling ?? null, savedContext) : null;
  const choice = applied ? saved : planned.style === "none" ? null : { style: planned.style, modifier: planned.modifier };
  const plan = choice ? planStyle(choice, applied ? savedContext : context, snapshot?.tiling ?? null, applied ? saved : currentStyle(snapshot?.tiling ?? null, savedContext)) : { bound: [], skipped: [], clashes: [] };
  const wants = applied
    ? { tile: tiling, style: choice?.style ?? "none" as const, modifier: choice?.modifier ?? "Alt" as const, trigger: main?.trigger.key ? main.trigger : null }
    : { tile: !!planned.tile, style: planned.style, modifier: planned.modifier, trigger: planned.trigger };
  const { needs, checked, check } = useNeeds(wants, applied);
  const expected = neededFor(wants, { platform, portal, gnome: extension.state !== "notNeeded" });

  const barHere = showsBar(host) && !limited;
  const coversMenuBar = barHere && hasMenuBar(host) && bar?.menuBarAutoHide === false;
  const saveBar = (request: BarSettingsRequest) => barSettings(request).then((next) => {
    onBar(next);
    return next;
  }, () => null);

  const steps = setupSteps(limited, resume ? tiling : draft.tile);
  const index = steps.indexOf(step);
  const asked = step === "statistics" || step === "done";
  const go = (to: StepId) => {
    moved.current = true;
    setDirection(steps.indexOf(to) >= index ? 1 : -1);
    setProblem(null);
    if (to === "apps" && !chosenRunning.current && running?.length) {
      chosenRunning.current = true;
      if (!Object.keys(draft.apps).length) {
        const apps = suggestLetters({}, running, menu);
        setPicked(Object.values(apps));
        setDraft((old) => ({ ...old, apps }));
      }
    }
    if (to === "apps") setDraft((old) => (old.trigger ? old : { ...old, trigger: choices[0] ?? null }));
    setStep(to);
  };

  const arrive = () => {
    setAllowing(false);
    if (asked && route !== "welcome") return;
    setRoute((old) => (old === "welcome" ? "quick" : old));
    void statistics.reload();
    go("statistics");
  };
  const finish = async (next: SetupDraft) => {
    if (busy || !config) return;
    setBusy(true);
    setProblem(null);
    try {
      await applySetup(next, { platform, layout, portal, bar: { shows: barHere, menuBar: hasMenuBar(host), on: !!bar?.enabled }, leaders: config, saveLeaders: save });
      if (barHere) await saveBar({});
      resumeAtDone(route === "custom");
      rememberSetupRoute(route === "custom" ? "custom" : "quick");
      await reload();
      setApplied(true);
      const needsFor = await check();
      if (unmet(needsFor({ tile: !!next.tile, style: next.style, modifier: next.modifier, trigger: next.trigger }))) setAllowing(true);
      else arrive();
    } catch (reason) {
      setProblem(String(reason).replace(/^Error: /, ""));
    } finally {
      setBusy(false);
    }
  };
  const leave = (next: View = applied && limited ? "leaders" : "live-workspaces") => {
    dismissSetup();
    if (!applied && config) void save(config);
    onDone(next, !applied);
  };
  const onward = (next: SetupDraft) => {
    const list = setupSteps(limited, next.tile);
    const to = list[list.indexOf(step) + 1];
    if (to === "statistics") void finish(next);
    else go(to);
  };
  const proceed = async () => {
    if (!statistics.busy && await statistics.confirm()) go("done");
  };
  const advance = () => {
    if (step === "done") return leave();
    if (step === "statistics") return void proceed();
    if (step === "workspaces") {
      const wrong = nameProblem(draft.names, snapshot?.workspaces);
      if (wrong) return setProblem(wrong);
    }
    onward(draft);
  };
  const skip = () => {
    const next: SetupDraft = { ...draft };
    if (step === "windows") Object.assign(next, { tile: null, style: "none" });
    if (step === "style") next.style = "none";
    if (step === "workspaces") Object.assign(next, { names: snapshot?.workspaces.length ? snapshot.workspaces.map(({ name }) => name) : NUMBERED, bar: true, hideMenuBar: true });
    if (step === "apps") Object.assign(next, { trigger: null, apps: {} });
    setDraft(next);
    onward(next);
  };
  const tile = (on: boolean) => setDraft((old) => {
    const style: StyleId = on ? (TILING_STYLES.some((id) => id === old.style) ? old.style : DEFAULT_STYLE) : "snap";
    return { ...old, tile: on, style, modifier: defaultModifier(platform, layout, style) };
  });
  const pickStyle = (style: StyleId) => setDraft((old) => ({
    ...old, style,
    modifier: modifiersFor(platform, style).includes(old.modifier) && old.style !== "snap" && old.style !== "none" ? old.modifier : defaultModifier(platform, layout, style),
  }));
  const quick = () => {
    setAllowFirst(false);
    const next = fresh();
    setDraft(next);
    return finish(next);
  };
  const quickly = useRef(from === "quick" ? quick : null);
  useEffect(() => {
    const run = quickly.current;
    quickly.current = null;
    if (run) void Promise.resolve().then(run);
  }, []);
  const customise = () => {
    moved.current = true;
    setAllowFirst(false);
    setRoute("custom");
    setStep(steps[0]);
    if (steps[0] === "apps") go("apps");
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (route === "welcome" || busy || !advances(event)) return;
    event.preventDefault();
    advance();
  };

  const heading = (text: string, sub?: string) => <div className="ob-heading"><h3 ref={title} tabIndex={-1}>{text}</h3>{sub && <p>{sub}</p>}</div>;
  const said = problem && <p className="msg bad" role="alert"><FileText text={problem} /></p>;
  let body: ReactNode;
  let width = "";
  if (route === "welcome") body = null;
  else if (step === "windows") {
    const demo = startDemo(DEFAULT_STYLE);
    const free = startDemo("none");
    const card = (on: boolean, name: string, text: string, picture: ReactNode) => (
      <button type="button" role="radio" aria-checked={draft.tile === on} tabIndex={draft.tile === on || (draft.tile === null && on) ? 0 : -1} aria-label={name} className="style-card ob-choice" onClick={() => tile(on)}>
        {picture}<span><b>{name}</b><i className="radio" /></span><small>{text}</small>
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
    const modify = (modifier: typeof draft.modifier) => setDraft({ ...draft, modifier });
    width = " wide";
    body = <>
      <div className="ob-pair">{heading("Choose a key style", STYLE_ABOUT[draft.style])}{choice && <ModifierSelect choice={choice} context={context} onChange={modify} />}</div>
      <StyleCards styles={styles} value={draft.style} defaultStyle={draft.tile ? DEFAULT_STYLE : undefined} onChange={pickStyle} />
      {choice ? <>
        <StyleNotes choice={choice} context={context} onModifier={modify} />
        <StylePreview key={choice.style} choice={choice} plan={plan} context={context} live={!sheet} onAllKeys={() => setSheet(true)} />
      </> : <p className="notice info" role="note"><span>You can still use a leader key to open apps.</span></p>}
    </>;
  } else if (step === "workspaces") {
    const count = draft.names.length;
    const nameThem = (names: string[]) => {
      setProblem(null);
      setDraft({ ...draft, names });
    };
    const rename = (at: number, name: string) => nameThem(draft.names.map((old, index) => (index === at ? name : old)));
    body = <>
      <div className="ob-pair">{heading("Name your Workspaces", "Group windows by project. Keep the numbers or type a name.")}
        <div className="ob-count">
          <button type="button" className="btn" aria-label="Remove a Workspace" disabled={count === 1} onClick={() => nameThem(draft.names.slice(0, -1))}>−</button>
          <b role="status" aria-label={plural(count, "Workspace")}>{count}</b>
          <button type="button" className="btn" aria-label="Add a Workspace" disabled={count >= 9} onClick={() => nameThem([...draft.names, String(count + 1)])}>+</button>
        </div></div>
      <ol className="ob-names">{draft.names.map((name, at) => {
        const key = choice && joinChord(choice.modifier, String(at + 1));
        const works = key && plan.bound.some(({ chord, own }) => chord === key && !own);
        return (
          <li key={at}><span className="ob-number" style={{ background: `var(--c${(at % 6) + 1})` }} aria-hidden="true">{at + 1}</span>
            <input aria-label={`Workspace ${at + 1}`} maxLength={32} value={name} placeholder={String(at + 1)} onChange={(event) => rename(at, event.target.value)} />
            {key && (works ? <Caps caps={[...modifierCaps(choice.modifier, platform, choice.modifier === HYPER), String(at + 1)]} /> : <span className="pill warn">Skipped</span>)}
          </li>
        );
      })}</ol>
      {choice ? <p className="ob-small"><Caps caps={[...modifierCaps(moveModifier(choice, platform), platform, choice.modifier === HYPER), "1"]} /> sends the focused window to the first Workspace and follows it.</p>
        : !barHere && <p className="ob-small">Switch between them in Workspaces.</p>}
      {barHere && <ul className="ob-bar" aria-label="Workspace bar">
        <li><span><b>Show the Workspace bar</b><small>See your Workspaces at the edge of the screen, and select one to switch.</small></span>
          <Switch label="Show the Workspace bar" checked={draft.bar} onChange={(on) => setDraft({ ...draft, bar: on })} /></li>
        {draft.bar && coversMenuBar && <li><span><b>Hide the menu bar</b><small>{draft.hideMenuBar ? "Makes room for the Workspace bar. Move the pointer to the top of the screen to see it." : "The menu bar will cover a Workspace bar at the top of the screen."}</small></span>
          <Switch label="Hide the menu bar" checked={draft.hideMenuBar} onChange={(hideMenuBar) => setDraft({ ...draft, hideMenuBar })} /></li>}
      </ul>}
    </>;
  } else if (step === "apps") {
    width = " wide";
    body = <>
      {heading("Leader and apps", "Open the Main menu with your leader, then press a letter to open an app.")}
      <AppsStep trigger={draft.trigger} apps={draft.apps} menu={menu} bound={plan.bound} installed={installed} running={running} picked={picked} choices={choices} status={status}
        onTrigger={(trigger) => setDraft({ ...draft, trigger })} onApps={(apps) => setDraft({ ...draft, apps })} />
    </>;
  } else if (step === "statistics") {
    width = " wide";
    body = <>
      {heading("Help improve Nimble", "A small daily summary shows which parts of Nimble people use and where it goes wrong.")}
      <HelpImprove statistics={statistics} />
    </>;
  } else {
    width = " mid";
    body = <Done heading={heading} tiling={tiling} choice={choice} plan={plan} context={savedContext} bar={barHere ? bar : null} onBar={saveBar} onBarChanged={() => title.current?.focus({ preventScroll: true })} main={main?.trigger.key ? main : null} needs={checked ? needs : []} onReview={() => setAllowing(true)} onBench={() => setCapturing(true)} />;
  }

  const rail = route === "custom" && (
    <ol className="ob-steps" aria-label={`Step ${index + 1} of ${steps.length}: ${STEP_LABELS[step]}`}>
      {steps.map((id, at) => {
        const state = id === step ? "current" : at < index ? "done" : "next";
        const inner = <><span className="ob-dot" aria-hidden="true">{state === "done" ? <Icon name="check" /> : at + 1}</span><span className="ob-label">{STEP_LABELS[id]}</span>
          <span className="visually-hidden">{state === "current" ? ", current step" : state === "done" ? ", completed" : ", not yet"}</span></>;
        return <li key={id} className={`ob-step ${state}`}>{state === "done" && !asked ? <button type="button" onClick={() => go(id)}>{inner}</button> : <span aria-current={state === "current" ? "step" : undefined}>{inner}</span>}</li>;
      })}
    </ol>
  );
  const enter = <kbd className="kc xs" aria-hidden="true">Enter</kbd>;
  const footer = step === "done" ? <>
    <button type="button" className="btn" onClick={() => setSheet(true)}>See all keys</button>
    <button type="button" className="btn ink" data-autofocus onClick={() => leave()}>{limited ? "Open Nimble" : "Go to Workspaces"} {enter}</button>
  </> : step === "statistics" ? (
    <button type="button" className="btn ink" data-autofocus aria-disabled={statistics.busy || undefined} onClick={() => void proceed()}>Continue {enter}</button>
  ) : <>
    <button type="button" className="btn ghost" disabled={busy} onClick={() => (index ? go(steps[index - 1]) : setRoute("welcome"))}><Icon name="back" />Back</button>
    <small className="ob-skip-note">{step === "workspaces" ? skipWorkspacesNote(barHere, coversMenuBar, snapshot?.workspaces.length) : SKIP_NOTES[step]}</small>
    <button type="button" className="btn ghost" disabled={busy} onClick={skip}>Skip this step</button>
    <button type="button" className="btn ink" disabled={busy || (step === "apps" && !draft.trigger)} onClick={advance}>{steps[index + 1] === "statistics" ? "Finish" : "Continue"} {enter}</button>
  </>;
  const welcome = route === "welcome";

  return (
    <>
      <Dialog title="Set up Nimble" page={welcome ? "plain" : "titled"} className="ob" onClose={() => { if (asked && !welcome) leave(); }} below={welcome ? undefined : rail} footer={welcome ? undefined : footer} onKeyDown={onKeyDown}
        headerActions={asked ? <button type="button" className="icon-btn" aria-label="Close" onClick={() => leave()}><Icon name="x" /></button>
          : <button type="button" className="btn ghost" disabled={busy} onClick={() => leave()}>Skip setup</button>}>
        {welcome ? <Welcome draft={planned} context={context} limited={limited} bar={barHere} coversMenuBar={coversMenuBar} heading={heading} permissions={expected.length > 0 && (platform !== "macos" || access.missing)} busy={busy} problem={said}
          onQuick={() => void quick()} onCustom={customise} onSkip={() => leave()} /> : (
          <div className="dlg-body ob-body">
            <div key={step} className={`ob-pane${width}`} style={{ "--from": `${direction * 18}px` } as CSSProperties}>{body}{said}</div>
          </div>
        )}
      </Dialog>
      {allowFirst && access.needs.length > 0 && <PermissionsDialog first needs={access.needs} onCheck={access.check} onClose={() => setAllowFirst(false)} />}
      {allowing && <PermissionsDialog needs={needs} onCheck={check} onClose={arrive} />}
      {sheet && <KeySheet bound={plan.bound} leaders={applied && config ? config.leaders : []} platform={platform} layout={layout} modifier={choice?.modifier}
        note={choice ? styleSummary(choice, platform) : undefined} onClose={() => setSheet(false)} />}
      {capturing && <NewWorkspace profiles={profiles} displays={displays} start="capture" onClose={() => setCapturing(false)} onCreate={(profile) => {
        change((list) => [...list, profile]);
        setCapturing(false);
        leave("workspaces");
      }} />}
    </>
  );
}

function Welcome({ draft, context, limited, bar, coversMenuBar, heading, permissions, busy, problem, onQuick, onCustom, onSkip }: {
  draft: SetupDraft;
  context: StyleContext;
  limited: boolean;
  bar: boolean;
  coversMenuBar: boolean;
  heading: (title: string, text?: string) => ReactNode;
  permissions: boolean;
  busy: boolean;
  problem: ReactNode;
  onQuick: () => void;
  onCustom: () => void;
  onSkip: () => void;
}) {
  const { platform } = context;
  const choice = { style: draft.style, modifier: draft.modifier };
  const plan = planStyle(choice, context);
  const { state, press } = useDemo(draft.style, plan.bound, context.workspaces, !limited && !busy);
  const count = context.workspaces.length;
  return (
    <div className="ob-welcome">
      <div className="ob-intro">
        <NimbleLogo size={64} enter />
        {heading("Welcome to Nimble", limited ? "Open your apps, folders and websites with a few keys." : "Keep windows side by side, switch between projects and open apps with a few keys.")}
        <ul className="ob-list">
          {limited ? <li className="notice info">This desktop doesn’t let apps move windows, so setup covers opening apps.</li> : <>
            <li><Icon name="tiles" /><span>{count === 4 ? "Four" : count} Workspace{count === 1 ? "" : "s"} with the Tiles layout</span></li>
            {bar && <li><Icon name="widgets" /><span>The Workspace bar{coversMenuBar ? " in place of the menu bar" : " to switch between them"}</span></li>}
            <li><Icon name="key" /><span>{STYLE_NAMES[DEFAULT_STYLE]} keys with <Caps caps={modifierCaps(draft.modifier, platform)} />{platform === "macos" && draft.modifier === "Alt" && " Option"}</span></li>
          </>}
          {draft.trigger && <li><Icon name="stack" /><span><LeaderCaps trigger={draft.trigger} platform={platform} size="sm" /> for your menu</span></li>}
        </ul>
        {problem}
        <div className="ob-start">
          <button type="button" className="btn ink" data-autofocus aria-disabled={busy || undefined} onClick={onQuick}>Quick start <Icon name="follow" /></button>
          <button type="button" className="btn" aria-disabled={busy || undefined} onClick={busy ? undefined : onCustom}>Set it up my way <small>{limited ? "3 short steps" : "Up to 6 short steps"}</small></button>
          <small>{permissions ? "Sets all of this, then shows what to allow." : "Sets all of this in one click."}</small>
        </div>
        <div className="ob-pair"><button type="button" className="btn ghost" disabled={busy} onClick={onSkip}>Skip setup</button><small>Leaves everything off.</small></div>
      </div>
      <div className="ob-preview"><div className="ob-stage">
        <DemoDesktop {...state} workspaces={context.workspaces} labels={context.labels} />
        {limited ? <p>Open an app with your leader, then one letter.</p> : <>
          <DirectionKeys large choice={choice} plan={plan} context={context} pressed={state.pressed} onPress={press} />
          <p role="status">{state.said || "Click a letter, or press it, to move between windows."}</p>
        </>}
      </div></div>
    </div>
  );
}
