import { usePageEvent } from "../runtime/usePageEvent";
import { rememberWorkspaceIds } from "../live-workspaces/keyBindings";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import Dialog from "../app/Dialog";
import { Icon } from "../app/icons";
import { runsCompositorCommand, useHost } from "../app/platform";
import { useToast } from "../app/toast";
import { useKeptFocus } from "../app/useKeptFocus";
import { useNarrowerThan } from "../app/useNarrowerThan";
import type { LeaderFocus } from "../leader/LeaderPage";
import PanelRow from "../leader/PanelRow";
import { workspacePaths } from "../leader/triggers";
import { useLeaders } from "../leader/useLeaders";
import { ACTIVITY_EVENT, workspace, type Displays, type Profile } from "./api";
import Arrange from "./Arrange";
import { DeskColors } from "./deskColors";
import { BenchSaveRecovery, BenchSaveStatus } from "./BenchSaveState";
import { healthOf, needsAttention, useHealthChecks } from "./health";
import Inspector from "./Inspector";
import NewWorkspace, { type Start } from "./NewWorkspace";
import Plate from "./Plate";
import { duplicateProfile, isOff, metaLine, plural, thingsText } from "./profile";
import RunProgress from "./RunProgress";
import { isRunning, needsRunPanel, settledCount } from "./run";
import { useActivation } from "./useActivation";
import { useWorkspaces } from "./useWorkspaces";
import FileText from "../app/FileText";
import "./workspace.css";
import "../live-workspaces/setup.css";
import "./benches.css";

interface Props {
  onShowLeader: (focus: LeaderFocus) => void;
  initialStart?: Start | null;
  focusBench?: { id: string; request: number } | null;
}

const LIBRARY_LAYOUT = 260 + 9 + 520;
const WIDE_LAYOUT = LIBRARY_LAYOUT + 9 + 360;

export default function WorkspacePage({ onShowLeader, initialStart = null, focusBench = null }: Props) {
  const host = useHost();
  const { platform } = host;
  const { snapshot, profiles, error, save, change, reload, retry, discard, hiddenRun, hideRun: setHiddenRun } = useWorkspaces();
  const { config } = useLeaders();
  const toast = useToast();
  const activation = useActivation();
  const [selected, setSelected] = useState<string | null>(null);
  const [arrived, setArrived] = useState<string | null>(null);
  const [creating, setCreating] = useState<Start | null>(initialStart);
  const [adjusting, setAdjusting] = useState<{ setup?: number } | null>(null);
  const compact = useNarrowerThan(WIDE_LAYOUT);
  const slim = useNarrowerThan(LIBRARY_LAYOUT);
  const [deskNames, setDeskNames] = useState<string[] | null>(null);
  const [deskColors, setDeskColors] = useState<Record<string, string>>({});
  const [displays, setDisplays] = useState<Displays | null>(null);
  const [activityTicks, setActivityTicks] = useState<Record<string, number>>({});
  const [seenFocus, setSeenFocus] = useState(0);
  const benchList = useRef<HTMLUListElement>(null);
  const emptyPage = useRef<HTMLDivElement>(null);
  if (focusBench && focusBench.request !== seenFocus) {
    setSeenFocus(focusBench.request);
    setSelected(focusBench.id);
    setCreating(null);
  }
  usePageEvent<string>(ACTIVITY_EVENT, ({ payload }) => {
    if (!payload) return;
    setActivityTicks((ticks) => ({ ...ticks, [payload]: (ticks[payload] ?? 0) + 1 }));
  });
  const allItems = useMemo(() => profiles.flatMap((profile) => profile.items), [profiles]);
  const checks = useHealthChecks(allItems, platform);
  const health = useCallback((item: Profile["items"][number]) => healthOf(item, platform, checks.installed), [platform, checks]);

  useEffect(() => {
    const read = () => workspace({ kind: "displays" }).then(setDisplays).catch(() => {});
    void read();
    window.addEventListener("focus", read);
    return () => window.removeEventListener("focus", read);
  }, []);

  useEffect(() => {
    let current = true;
    workspace({ kind: "deskNames" })
      .then((names) => { if (current) setDeskNames(names ?? null); })
      .catch(() => { if (current) setDeskNames(null); });
    workspace({ kind: "deskColors" }).then((colors) => { if (current) setDeskColors(colors ?? {}); }).catch(() => {});
    workspace({ kind: "deskIds" }).then((ids) => { if (current && Array.isArray(ids)) rememberWorkspaceIds(ids); }).catch(() => {});
    return () => { current = false; };
  }, [snapshot?.revision]);

  const current = profiles.find(({ id }) => id === selected) ?? profiles[0] ?? null;
  const run = activation.activation && activation.activation.id !== hiddenRun ? activation.activation : null;
  const running = activation.active;
  const keepFocus = useKeptFocus(running || activation.busy, () =>
    document.querySelector<HTMLElement>(".benches-page .run-foot button:enabled") ?? document.querySelector<HTMLElement>(".benches-page .wi-actions button:enabled"));
  const runInProgress = run && isRunning(run);
  const stopRun = () => { if (run) void activation.cancel(run.id); };
  const hideRun = () => { if (run) setHiddenRun(run.id); };
  const lastRun = activation.activation;
  const failures = new Map(lastRun?.items.flatMap(({ id, result }) => result.state === "failed" ? [[id, result.reason] as const] : []));
  const issuesOf = (profile: Profile) => profile.items.filter((item) => !isOff(profile, item.id) && (needsAttention(health(item)) || (lastRun?.profileId === profile.id && failures.has(item.id)))).length;
  const attention = profiles.filter((profile) => issuesOf(profile) > 0);

  const profileChange = (next: Profile, options?: { quiet?: boolean }) => change((list) => list.map((profile) => (profile.id === next.id ? next : profile)), options);

  if (!snapshot || error) {
    return (
      <div className="loading" role="status">
        {error ? (
          <>
            <p><FileText text={error} /></p>
            <button type="button" className="btn" onClick={() => void reload()}>Try again</button>
          </>
        ) : "Loading Benches…"}
      </div>
    );
  }

  const dialog = creating && (
    <NewWorkspace
      profiles={profiles}
      displays={displays} deskNames={deskNames}
      start={creating}
      onClose={() => setCreating(null)}
      onCreate={(profile) => {
        change((list) => [...list, profile]);
        setCreating(null);
        setSelected(profile.id);
        setArrived(profile.id);
        toast(`Created ${profile.name}`);
        requestAnimationFrame(() => benchList.current?.querySelector<HTMLElement>('[aria-current="true"]')?.focus({ preventScroll: true }));
      }}
    />
  );

  if (!profiles.length) {
    return (
      <>
        {run && (runInProgress || needsRunPanel(run)) && <div className="bench-empty-run"><RunProgress key={run.id} activation={run} busy={activation.busy} onCancel={stopRun} onDone={hideRun} /></div>}
        <div className="emptyws" ref={emptyPage}>
          {save.state !== "saved" && <>
            <p className="wi-meta" role="status"><BenchSaveStatus save={save} /></p>
            <BenchSaveRecovery save={save} onRetry={retry} onDiscard={() => void discard()} />
          </>}
          <svg className="empty-art" viewBox="0 0 220 90" aria-hidden="true">
            <rect x="2" y="4" width="132" height="76" rx="6" fill="none" style={{ stroke: "var(--ink-3)" }} strokeWidth="1.5" />
            <rect x="146" y="30" width="72" height="50" rx="5" fill="none" style={{ stroke: "var(--ink-3)" }} strokeWidth="1.5" />
            <rect x="10" y="12" width="74" height="60" rx="3" fill="none" style={{ stroke: "var(--line-2)" }} strokeDasharray="4 3" strokeWidth="1.5" />
            <rect x="90" y="12" width="36" height="60" rx="3" fill="none" style={{ stroke: "var(--line-2)" }} strokeDasharray="4 3" strokeWidth="1.5" />
            <rect x="153" y="37" width="58" height="36" rx="3" fill="none" style={{ stroke: "var(--line-2)" }} strokeDasharray="4 3" strokeWidth="1.5" />
            <circle cx="47" cy="42" r="4" style={{ fill: "var(--signal)" }} />
          </svg>
          <h2>Open a whole project in one go</h2>
          <p>A Bench opens the apps, folders, websites and commands a project needs, then puts each window where it belongs.</p>
          <div className="row">
            <button type="button" className="btn ink" onClick={() => setCreating("capture")}><Icon name="capture" />From what's open now</button>
            <button type="button" className="btn" onClick={() => setCreating("blank")}><Icon name="blank" />Start blank</button>
          </div>
        </div>
        {dialog}
      </>
    );
  }

  const recovered = snapshot.recoveredFrom && <p className="notice warn file-notice" role="status"><Icon name="warn" /><span>Opened the last good copy of your configuration. <FileText text={snapshot.recoveredFrom} /></span></p>;

  return (
    <DeskColors value={deskColors}>
    <div className={`benches-page${compact ? " compact" : ""}${slim ? " slim" : ""}`} {...keepFocus}>
      {slim && recovered}
      <PanelRow panel="benches-library" compact={slim} minRemaining={compact ? 520 : 520 + 9 + 360} first={(
      <aside className="list-pane" aria-label="Benches">
        <div className="lp-head">
          <h1>Benches</h1>
          <div className="row">
            <button type="button" className="btn ink sm" title="New Bench" onClick={() => setCreating("start")}><Icon name="plus" /><span>New</span></button>
          </div>
        </div>
        <p className="lp-sub">{plural(profiles.length, "Bench", "Benches")} · recipes you run</p>
        {attention.length > 0 && (
          <button type="button" className="health-sum" onClick={() => setSelected(attention[(attention.findIndex(({ id }) => id === current?.id) + 1) % attention.length].id)}>
            <Icon name="warn" />
            {plural(attention.length, "Bench", "Benches")} {attention.length === 1 ? "needs" : "need"} attention
          </button>
        )}
        {!slim && recovered}
        <ul ref={benchList} className="wsl" aria-label="Bench list">
          {profiles.map((profile) => {
            const keys = workspacePaths(config?.leaders ?? [], profile.id).find((path) => path.mode === "activate");
            const issues = issuesOf(profile);
            const mine = runInProgress && run.profileId === profile.id ? run : null;
            const damaged = snapshot.profileErrors[profile.id];
            return (
              <li key={profile.id} className={profile.id === current?.id ? "on" : undefined}>
                <button type="button" className={`wsr${profile.id === current?.id ? " sel" : ""}${profile.id === arrived ? " flash" : ""}`} aria-current={profile.id === current?.id} aria-label={`${profile.name}, ${damaged ? "needs fixing" : metaLine(profile, platform, runsCompositorCommand(host, profile))}${keys ? `, keys ${keys.keys.join(" ")}` : ""}${issues > 0 || damaged ? ", needs attention" : ""}`} title={slim ? profile.name : undefined} onClick={() => setSelected(profile.id)}>
                  <Plate profile={profile} />
                  <span className="wsr-txt">
                    <b>{profile.name}</b>
                    <small className={(damaged || issues) && !mine ? "warn" : undefined}>{mine ? `${settledCount(mine)} of ${mine.items.length}` : damaged ? "Needs fixing" : issues ? "Needs attention" : thingsText(profile)}</small>
                  </span>
                  <span className="wsr-end">
                    {keys?.keys.map((key, index) => <kbd key={index} className="kc xs">{key}</kbd>)}
                  </span>
                  {mine && <span className="rowprog" aria-hidden="true"><i style={{ width: `${(settledCount(mine) / Math.max(1, mine.items.length)) * 100}%` }} /></span>}
                </button>
                <button type="button" className="wsr-go" aria-label={`Launch ${profile.name}`} disabled={running || save.state !== "saved" || profile.items.every(({ id }) => isOff(profile, id)) || !!damaged} onClick={() => void activation.activate(profile.id, snapshot)}>
                  <Icon name="launch" />
                </button>
              </li>
            );
          })}
        </ul>
        <div className="lp-foot"><p>Selecting a Bench never runs it.</p></div>
      </aside>
      )} second={current && (
            <Inspector
              key={current.id}
              profile={current}
              profiles={profiles}
              compact={compact}
              runError={activation.errorFor(current.id)}
              damaged={snapshot.profileErrors[current.id]}
              displays={displays} deskNames={deskNames}
              save={save.state === "waiting" && save.bench && save.bench.id !== current.id ? { ...save, problem: `${save.bench.name} needs fixing first. ${save.problem}` } : save}
              onRetrySave={retry}
              onDiscardEdits={() => void discard()}
              health={health}
              activation={run}
              failures={lastRun?.profileId === current.id ? failures : new Map<string, string>()}
              running={running}
              busy={activation.busy}
              arrive={arrived === current.id}
              activityVersion={
                (activation.activation?.profileId === current.id && !running ? activation.activation.id : 0)
                + (activityTicks[current.id] ?? 0) * 10000
              }
              onChange={profileChange}
              onEdit={(edit) => change((list) => list.map((profile) => profile.id === current.id ? edit(profile) : profile))}
              onLaunch={() => void activation.activate(current.id, snapshot)}
              onSwitch={() => void activation.switchBench(current.id, snapshot)}
              onRearrange={() => void activation.restore(current.id, snapshot)}
              onCancel={stopRun}
              onDoneRun={hideRun}
              onDuplicate={() => {
                const copy = duplicateProfile(current, profiles);
                change((list) => [...list, copy]);
                setSelected(copy.id);
                setArrived(copy.id);
                toast(`Duplicated as ${copy.name}`);
                requestAnimationFrame(() => benchList.current?.querySelector<HTMLElement>('[aria-current="true"]')?.focus({ preventScroll: true }));
              }}
              onDelete={() => {
                change((list) => list.filter(({ id }) => id !== current.id));
                setSelected(null);
                requestAnimationFrame(() => (benchList.current?.querySelector<HTMLElement>('[aria-current="true"]')
                  ?? emptyPage.current?.querySelector<HTMLElement>(".row .btn"))?.focus({ preventScroll: true }));
              }}
              onAdjust={(setup) => setAdjusting({ setup })}
              onShowLeader={onShowLeader}
            />
      )} />
      {dialog}
      {adjusting && current && (
        <Dialog title={current.name} eyebrow="Arrange windows" onClose={() => setAdjusting(null)} footer={
          <>
            <span className="why">{save.state === "saved" || save.state === "saving" ? <><Icon name="info" />Changes save as you go.</> : <BenchSaveStatus save={save} />}</span>
            <button type="button" className="btn ink" onClick={() => setAdjusting(null)}>Done</button>
          </>
        }>
          <div className="dlg-body">
            <Arrange profile={current} displays={displays} deskNames={deskNames} initialSetup={adjusting.setup} onChange={profileChange} />
          </div>
        </Dialog>
      )}
    </div>
    </DeskColors>
  );
}
