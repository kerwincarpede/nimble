import "./App.css";
import { listen } from "@tauri-apps/api/event";
import { BAR_OPEN_BENCHES_EVENT, BAR_OPEN_PAGE_EVENT, BAR_OPEN_WORKSPACES_EVENT } from "./bar/api";
import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";
import { flushSync } from "react-dom";
import { setMainWindowStandalone } from "./app/api";
import { HostContext, showsBar, type Host } from "./app/platform";
import { OpenAppRulesContext } from "./app/openAppRules";
import { OpenSetupContext } from "./app/openSetup";
import { OpenSettingsContext, type SettingsSection } from "./app/openSettings";
import Settings from "./app/Settings";
import { shortcutKey } from "./leader/menuKeys";
import Toolbar, { type View } from "./app/Toolbar";
import { ToastProvider } from "./app/toasts";
import { useToast } from "./app/toast";
import { textSizeStep, type TextSizeStep } from "./app/textSize";
import UpdateDialog from "./app/UpdateDialog";
import { useOpened } from "./app/useOpened";
import { useTextSize } from "./app/useTextSize";
import { useUpdates } from "./app/useUpdates";
import ConflictNotice from "./live-workspaces/ConflictNotice";
import { DISPLAYS, focusOn, hasStartedWork, hasUnfinishedWork, leaveOpenPage, TITLE_ID, type Page } from "./live-workspaces/page";
import LiveKeySheet from "./live-workspaces/LiveKeySheet";
import { useReadKeyLayout } from "./live-workspaces/useKeyLayout";
import WorkspacesPage from "./live-workspaces/WorkspacesPage";
import { remember, remembered } from "./leader/storage";
import LeaderPage, { type LeaderFocus } from "./leader/LeaderPage";
import { useDraftSnippets } from "./leader/useDraftSnippets";
import type { WorkspaceLayerDraft } from "./leader/useWorkspaceLayerEditor";
import { OpenSnippetsContext } from "./leader/openSnippets";
import SaveBar from "./leader/SaveBar";
import { LeadersContext, useLeaderStore } from "./leader/useLeaders";
import { setupDismissed, setupResumes } from "./onboarding/dismissed";
import FirstRun, { type SetupStart } from "./onboarding/FirstRun";
import { NEW_SNIPPET_EVENT } from "./snippets/api";
import SnippetsPage from "./snippets/SnippetsPage";
import type { SnippetDraft } from "./snippets/draft";
import { statistics } from "./statistics/api";
import StatisticsPage from "./statistics/StatisticsPage";
import { useTileLater } from "./onboarding/useTileLater";
import { MAIN_SHOWN_EVENT, RULE_FROM_WINDOW_EVENT, runtime, SHOW_KEYS_EVENT, type RuleSource } from "./runtime/api";
import { workspace } from "./workspace/api";
import { useLanded } from "./workspace/useLanded";
import { WorkspacesContext, useWorkspaceStore } from "./workspace/useWorkspaces";
import WorkspacePage from "./workspace/WorkspacePage";

const ORDER: View[] = ["live-workspaces", "workspaces", "leaders", "snippets"];

function TextSizeKeys({ macos, step }: { macos: boolean; step: (step: TextSizeStep) => Promise<string | null> }) {
  const toast = useToast();
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;
      const which = textSizeStep(event, macos);
      if (!which) return;
      event.preventDefault();
      void step(which).then((problem) => {
        if (problem) toast(`Couldn't change the text size: ${problem}`, "warn");
      });
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [macos, step, toast]);
  return null;
}

function App() {
  const [host, setHost] = useState<Host>({ platform: "macos", wayland: false });
  const workspaces = useWorkspaceStore();
  const { hideRun } = workspaces;
  const landed = useLanded();
  const leaders = useLeaderStore();
  const workspaceLayerDraft = useState<WorkspaceLayerDraft | null>(null);
  useDraftSnippets(workspaceLayerDraft);
  const snippetDraft = useState<SnippetDraft | null>(null);
  const [askedSnippet, setAskedSnippet] = useState<string | null>(null);
  const [view, setView] = useState<View>(() => ORDER.find((view) => view === remembered("nimble.view")) ?? "live-workspaces");
  const [page, setPage] = useState<Page>(DISPLAYS);
  const [pageRequest, setPageRequest] = useState(0);
  const [from, setFrom] = useState(0);
  const [settings, setSettings] = useState<SettingsSection | null>(null);
  const [setup, setSetup] = useState<SetupStart | null>(null);
  const [keysOpen, setKeysOpen] = useState(false);
  const keysBlocked = useRef(false);
  const [setupDecided, setSetupDecided] = useState(false);
  const [asking, setAsking] = useState(false);
  const askAboutStatistics = useCallback(() => {
    statistics().then(({ confirmed }) => setAsking(!confirmed)).catch(() => {});
  }, []);
  if (!setupDecided && leaders.config !== null && workspaces.snapshot !== null) {
    setSetupDecided(true);
    setKeysOpen(false);
    if (setupResumes()) setSetup("resume");
    else if (!setupDismissed() && !leaders.config.leaders.length && !workspaces.profiles.length) setSetup("new");
  }
  const opened = useOpened();
  useTileLater();
  useReadKeyLayout();
  const updates = useUpdates();
  const textSize = useTextSize();
  const [focus, setFocus] = useState<LeaderFocus | null>(null);
  const [focusCount, setFocusCount] = useState(0);
  const [focusBench, setFocusBench] = useState<{ id: string; request: number } | null>(null);
  const focusBenchSeq = useRef(0);

  const readDisplays = useCallback(() => {
    workspace({ kind: "displays" }).then((displays) => setHost((current) => ({
      ...current,
      wayland: displays.wayland,
      waylandSession: displays.waylandSession ?? displays.wayland,
      compositor: displays.compositor ?? null,
    }))).catch(() => {});
  }, []);

  useEffect(() => {
    runtime({ kind: "platform" }).then((platform) => setHost((current) => ({ ...current, platform }))).catch(() => {});
    runtime({ kind: "barSupport" }).then((bar) => setHost((current) => ({ ...current, bar }))).catch(() => {});
    readDisplays();
  }, [readDisplays]);

  const waiting = host.compositor?.ready === false;
  useEffect(() => {
    if (!waiting) return;
    window.addEventListener("focus", readDisplays);
    return () => window.removeEventListener("focus", readDisplays);
  }, [waiting, readDisplays]);

  const updateDialog = updates.dialog;
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;
      const macos = host.platform === "macos";
      const modifier = macos ? event.metaKey : event.ctrlKey;
      if (modifier && shortcutKey(event) === ",") {
        event.preventDefault();
        if (updateDialog) return;
        setKeysOpen(false);
        setSettings((current) => current ?? "general");
        return;
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [host.platform, updateDialog]);

  const go = useCallback((next: View) => {
    setFocusBench(null);
    remember("nimble.view", next);
    setView((current) => {
      if (current !== next) setFrom(ORDER.indexOf(next) > ORDER.indexOf(current) ? 14 : -14);
      return next;
    });
  }, []);

  const openPage = useCallback((next: Page) => {
    leaveOpenPage(".view");
    setPage(next);
    setPageRequest((count) => count + 1);
    go("live-workspaces");
  }, [go]);

  const uncover = useCallback(() => {
    setSettings(null);
    setKeysOpen(false);
  }, []);

  const settingUp = useRef(true);
  useEffect(() => {
    settingUp.current = !setupDecided || setup !== null;
  }, [setupDecided, setup]);
  useEffect(() => {
    if (setupDecided && !settingUp.current) askAboutStatistics();
  }, [setupDecided, askAboutStatistics]);

  useEffect(() => {
    const stop = listen(MAIN_SHOWN_EVENT, () => {
      if (!settingUp.current) askAboutStatistics();
      if (hasUnfinishedWork()) return;
      const focused = leaveOpenPage();
      flushSync(() => {
        setPage(DISPLAYS);
        setPageRequest((count) => count + 1);
      });
      if (focused) focusOn(TITLE_ID);
    }, { target: "main" });
    return () => void stop.then((unlisten) => unlisten()).catch(() => {});
  }, [askAboutStatistics]);

  useEffect(() => {
    const stop = listen<{ toggle: boolean }>(SHOW_KEYS_EVENT, ({ payload }) => {
      if (!keysBlocked.current) setKeysOpen((open) => !(open && payload?.toggle));
    }, { target: "main" });
    return () => void stop.then((unlisten) => unlisten()).catch(() => {});
  }, []);

  useEffect(() => {
    const stop = listen<RuleSource>(RULE_FROM_WINDOW_EVENT, ({ payload }) => {
      if (hasUnfinishedWork()) return;
      uncover();
      openPage({ kind: "rules", from: payload });
    }, { target: "main" });
    return () => void stop.then((unlisten) => unlisten()).catch(() => {});
  }, [openPage, uncover]);

  useEffect(() => {
    keysBlocked.current = setup !== null || asking;
  }, [setup, asking]);
  const standalone = setup !== null || asking;
  useEffect(() => {
    setMainWindowStandalone(standalone).catch(() => {});
  }, [standalone]);
  const setupSettled = useCallback(() => { keysBlocked.current = false; }, []);

  const barShown = showsBar(host);
  useEffect(() => {
    if (!barShown) return;
    const stop = listen(BAR_OPEN_WORKSPACES_EVENT, () => {
      uncover();
      if (hasStartedWork()) return;
      leaveOpenPage(".view");
      go("live-workspaces");
    }, { target: "main" });
    const stopBenches = listen<string | null>(BAR_OPEN_BENCHES_EVENT, ({ payload }) => {
      uncover();
      if (hasStartedWork()) return;
      leaveOpenPage(".view");
      go("workspaces");
      if (payload) {
        focusBenchSeq.current += 1;
        setFocusBench({ id: payload, request: focusBenchSeq.current });
        hideRun(null);
      }
    }, { target: "main" });
    const stopPage = listen<string | null>(BAR_OPEN_PAGE_EVENT, ({ payload }) => {
      uncover();
      if (hasStartedWork()) return;
      openPage({ kind: "widgets", open: payload === "github" ? "github" : "aiUsage" });
    }, { target: "main" });
    return () => {
      void stop.then((unlisten) => unlisten()).catch(() => {});
      void stopBenches.then((unlisten) => unlisten()).catch(() => {});
      void stopPage.then((unlisten) => unlisten()).catch(() => {});
    };
  }, [go, openPage, uncover, barShown, hideRun]);
  useEffect(() => {
    const stop = listen<{ name: string }>(NEW_SNIPPET_EVENT, ({ payload }) => {
      uncover();
      if (hasStartedWork()) return;
      leaveOpenPage(".view");
      setAskedSnippet(payload.name);
      go("snippets");
    }, { target: "main" });
    return () => void stop.then((unlisten) => unlisten()).catch(() => {});
  }, [go, uncover]);
  const shown: View = view;

  const openSettings = useCallback((section: SettingsSection = "general") => setSettings(section), []);
  const openSetup = useCallback((start: SetupStart = "new") => setSetup(start), []);
  const openAppRules = useCallback(() => openPage({ kind: "rules" }), [openPage]);

  const showWorkspaces = useCallback(() => go("live-workspaces"), [go]);
  const showSnippets = useCallback(() => go("snippets"), [go]);

  const snippetTaken = useCallback(() => setAskedSnippet(null), []);

  const showLeader = useCallback((next: LeaderFocus) => {
    setFocus(next);
    setFocusCount((n) => n + 1);
    go("leaders");
  }, [go]);

  return (
    <HostContext.Provider value={host}>
      <WorkspacesContext.Provider value={workspaces}>
        <LeadersContext.Provider value={leaders}>
          <OpenSettingsContext.Provider value={openSettings}>
          <OpenAppRulesContext.Provider value={openAppRules}>
          <OpenSetupContext.Provider value={openSetup}>
          <OpenSnippetsContext.Provider value={showSnippets}>
          <div className={`app${leaders.dirty || workspaceLayerDraft[0] ? " dirty" : ""}`}>
            <ToastProvider>
              <TextSizeKeys macos={host.platform === "macos"} step={textSize.step} />
              <ConflictNotice show={showWorkspaces} />
              <Toolbar view={shown} onView={go} onLeader={(leaderId) => showLeader({ leaderId })} onSettings={() => openSettings()} updates={updates} onUpdates={() => openSettings("updates")} onKeys={() => setKeysOpen(true)} landed={landed} />
              <main className="content">
                {opened && <div key={shown} className="view enter" style={{ "--from": `${from}px` } as CSSProperties}>
                  {shown === "live-workspaces" ? <WorkspacesPage start={page} request={pageRequest} onPage={setPage} /> : shown === "workspaces" ? <WorkspacePage onShowLeader={showLeader} focusBench={focusBench} /> : shown === "snippets" ? <SnippetsPage draftState={snippetDraft} onShowLeader={showLeader} asked={askedSnippet} onAsked={snippetTaken} /> : <LeaderPage key={focusCount} focus={focus} workspaceLayerDraft={workspaceLayerDraft} />}
                </div>}
              </main>
              {setup && (
                <FirstRun start={setup} onSettled={setupSettled} onDone={(next, keys) => {
                  setSetup(null);
                  if (keys) openPage({ kind: "keys" });
                  else if (next === "live-workspaces") openPage(DISPLAYS);
                  else go(next);
                }} />
              )}
              <SaveBar />
              {asking && !setup && <StatisticsPage onClose={() => setAsking(false)} />}
              {settings && <Settings section={settings} onSection={setSettings} onClose={() => setSettings(null)} updates={updates} textSize={textSize} />}
              {updates.dialog && <UpdateDialog updates={updates} />}
              {keysOpen && <LiveKeySheet onClose={() => setKeysOpen(false)} />}
            </ToastProvider>
          </div>
          </OpenSnippetsContext.Provider>
          </OpenSetupContext.Provider>
          </OpenAppRulesContext.Provider>
          </OpenSettingsContext.Provider>
        </LeadersContext.Provider>
      </WorkspacesContext.Provider>
    </HostContext.Provider>
  );
}

export default App;
