import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore, type ReactNode } from "react";
import { Icon } from "../app/icons";
import { showsBar, useHost, waylandKeys } from "../app/platform";
import { useToast } from "../app/toast";
import { useKeptFocus } from "../app/useKeptFocus";
import { useNarrowerThan } from "../app/useNarrowerThan";
import { useHighlight } from "../focus/useHighlight";
import PanelRow from "../leader/PanelRow";
import { remember, remembered } from "../leader/storage";
import { openConfigFile } from "../runtime/editor";
import { savingSettings, subscribeSettings } from "../runtime/settingStore";
import { useInstalledApps } from "../workspace/apps";
import { liveWorkspaces, saveTiling, type Management, type NamedWorkspace, type WorkspaceEdit, type WorkspaceSnapshot } from "./api";
import AppRulesPage from "./AppRulesPage";
import AwayDisplay, { type KeptPart } from "./AwayDisplay";
import { themeText } from "./bar-page/words";
import { DisplayBarCard, DisplayGapsCard, DisplayLayoutCard } from "./DisplayCards";
import EventsPage from "./EventsPage";
import { EVENTS } from "./events";
import MousePage from "./MousePage";
import { guideHidden, guideSteps, noteFocusSeen, setGuideHidden } from "./guideSteps";
import { bindKey, chordsFor, freeDigits, hasKeys, keyBlocker, refusedChords, restoreBindings, unbindKey, windowCells, workspaceBindings, workspaceKey, workspaceKeyCount } from "./keyBindings";
import { currentStyle, workspaceModifiers } from "./keyStyles";
import { workspaceLabels } from "./labels";
import { useKeyLayout } from "./useKeyLayout";
import KeysPage from "./KeysPage";
import LayoutPage from "./LayoutPage";
import { conflictNotice } from "./managementState";
import { tileLater } from "../onboarding/dismissed";
import ManagementStrip from "./ManagementStrip";
import { mouseSummary } from "./mouse";
import DesktopMap, { type DesktopMapProps } from "./map/DesktopMap";
import { displayLayout } from "./map/layout";
import { awayDisplays, forgetRule, keptIds, noteDisplays, withoutDisplay, type NotConnected } from "./map/remembered";
import { DISPLAY_BAR_ID, DISPLAYS, focusOn, GUIDE_ID, pageKey, plural, TITLE_ID, type Page } from "./page";
import { usePageFit } from "./pageFit";
import { DisplayHead, PageHead, SaveStatus, type SaveState } from "./PageParts";
import { preferring, undoPreferences } from "./preferences";
import { displayState, type Displays } from "./presentation";
import { ruleRows } from "./ruleModel";
import { clearDisplayMainAndStack } from "./mainAndStack";
import { clearDisplayPeek } from "./scrolling";
import type { SetupProps } from "./SetupControls";
import SetupChecklist from "./SetupChecklist";
import { allDisplays, clearDisplayGaps, restoreRule, ruleFor, setDisplayLayout } from "./tiling";
import ThemesPage, { type ThemeMapOptions } from "./themes-page/ThemesPage";
import { useWidgetsSetUp, widgetsText } from "./widgets-page/setup";
import WidgetsPage from "./widgets-page/WidgetsPage";
import { useAppRules } from "./useAppRules";
import { useBarSettings } from "./useBarSettings";
import { useWorkspaceSnapshot } from "./useWorkspaceSnapshot";
import WorkspaceDialog, { type WorkspaceDialogue } from "./WorkspaceDialog";
import { WorkspaceCards, WorkspaceHead } from "./WorkspaceDetail";
import WorkspaceMenu, { type MenuEntry } from "./WorkspaceMenu";
import { undoUnchanged, type ZoneCommit } from "./zones/commit";
import { DEFAULT_LEVEL, layoutTitle, resolveZones } from "./zones/settings";
import ZoneEditor, { type ZoneEditorTarget } from "./zones/ZoneEditor";
import "./workspaces.css";
import "./map/map.css";
import "./setup.css";
import "./pages.css";
import "./scrolling.css";

const UPGRADE_DISMISSED_KEY = "nimble.workspaces.upgradeNoticeDismissed";
/** The bar page keeps its map short, so the deck below it stays in view. */
const THEMES_MAP_TALLEST = 220;
const SHOW_AWAY_KEY = "nimble.workspaces.showDisconnectedDisplays";
const KEPT_FIELDS: Record<KeptPart, Parameters<typeof restoreRule>[2]> = { layout: ["layout"], gaps: ["inner", "outer"], "side windows": ["scrolling"], "main area": ["mainAndStack"] };

/** Sentences for the codes the backend refuses a management change with. */
const MANAGEMENT_REFUSALS: Record<string, string> = {
  permissionRequired: "Window management needs Accessibility permission. Allow Nimble in Settings → Permissions.",
  unsupported: "Window management isn’t available on this system.",
  quitting: "Nimble is quitting.",
};

function sameWorkspace(snapshot: WorkspaceSnapshot | null, { id, name }: NamedWorkspace): NamedWorkspace | undefined {
  return snapshot?.workspaces.find((row) => id ? row.id === id : row.name === name);
}

export default function WorkspacesPage({ start = DISPLAYS, request = 0, onPage }: {
  start?: Page;
  request?: number;
  onPage?: (page: Page) => void;
} = {}) {
  const host = useHost();
  const { platform } = host;
  const barShown = showsBar(host);
  const { snapshot, loading, error, accept: show, reload } = useWorkspaceSnapshot();
  const installed = useInstalledApps();
  const connected = (snapshot?.status.displays ?? []).map((display) => display.id).sort().join("\n");
  const bar = useBarSettings(connected);
  const [highlight] = useHighlight();
  const widgetsSetUp = useWidgetsSetUp();
  const settingsSaving = useSyncExternalStore(subscribeSettings, savingSettings);
  const [page, setPage] = useState<Page>(start);
  const [answered, setAnswered] = useState(request);
  if (answered !== request) {
    setAnswered(request);
    setPage(start);
  }
  const [flash, setFlash] = useState(0);
  const [hideGuide, setHideGuide] = useState(guideHidden);
  const [guideOpened, setGuideOpened] = useState(false);
  const [dialogue, setDialogue] = useState<{ value: WorkspaceDialogue; base: WorkspaceSnapshot } | null>(null);
  const [zoneEditor, setZoneEditor] = useState<ZoneEditorTarget | null>(null);
  const [pendingEdits, setPendingEdits] = useState(0);
  const saving = pendingEdits > 0;
  const [failure, setFailure] = useState<{ message: string; kind: "save" | "management" } | null>(null);
  const [pendingSaves, setPendingSaves] = useState(0);
  const [announcement, setAnnouncement] = useState("");
  const toast = useToast();
  const compact = useNarrowerThan(860);
  const main = useRef<HTMLElement>(null);
  const latest = useRef<WorkspaceSnapshot | null>(null);
  const saves = useRef<Promise<unknown>>(Promise.resolve());
  const queue = useCallback(<T,>(task: () => Promise<T>, writesConfig = true) => {
    if (writesConfig) setPendingSaves((count) => count + 1);
    const run = saves.current.catch(() => {}).then(task);
    saves.current = run;
    return writesConfig ? run.finally(() => setPendingSaves((count) => count - 1)) : run;
  }, []);
  const [upgradeDismissed, setUpgradeDismissed] = useState(() => remembered(UPGRADE_DISMISSED_KEY) === "true");
  const [showAway, setShowAway] = useState(() => remembered(SHOW_AWAY_KEY) === "true");
  const [dismissedNotice, setDismissedNotice] = useState<string | null>(null);

  const fit = usePageFit(main, !!snapshot);

  const openKey = pageKey(page);
  useEffect(() => {
    if (main.current) main.current.scrollTop = 0;
  }, [openKey]);
  useEffect(() => { onPage?.(page.kind === "widgets" ? { ...page, open: undefined } : page); }, [page, onPage]);
  useEffect(() => { if (page.kind === "themes") noteFocusSeen(); }, [page]);
  useEffect(() => {
    latest.current = snapshot;
  }, [snapshot]);
  const accept = useCallback((next: WorkspaceSnapshot) => {
    latest.current = next;
    show(next);
  }, [show]);
  const rulesRevision = useCallback(() => latest.current?.revision, []);
  const rulesSaved = useCallback(async () => accept(await liveWorkspaces({ kind: "load" })), [accept]);
  const rules = useAppRules({ queue, revision: rulesRevision, saved: rulesSaved });
  const keepFocus = useKeptFocus(saving || rules.saving);

  const rows = snapshot?.workspaces ?? [];
  const layout = useKeyLayout();
  const portal = waylandKeys(host);
  const modifiers = useMemo(() => workspaceModifiers(snapshot && currentStyle(snapshot.tiling, {
    platform, layout, portal, workspaces: snapshot.workspaces.map((row) => row.name), labels: workspaceLabels(snapshot.workspaces), leaderKeys: snapshot.leaderKeys,
  }), platform), [snapshot, platform, layout, portal]);
  const openPage = (next: Page) => setPage(next);
  const goTo = (next: Page, focus = TITLE_ID) => {
    openPage(next);
    requestAnimationFrame(() => focusOn(focus));
  };
  const openFromPage = (next: Page) => {
    if (next.kind !== "displays" || next.part !== "bar") return goTo(next);
    setFlash((count) => count + 1);
    goTo(next, DISPLAY_BAR_ID);
  };
  const openFromMap = (next: Page) => {
    if (next.kind === "displays" && next.part === "bar") openFromPage(next);
    else openPage(next);
  };
  const openDialog = (value: WorkspaceDialogue) => {
    if (!snapshot) return;
    setFailure(null);
    setDialogue({ value, base: snapshot });
  };
  const create = () => openDialog({ kind: "create" });

  const queueEdit = <T,>(task: () => Promise<T>, writesConfig = true) => {
    setPendingEdits((count) => count + 1);
    return queue(task, writesConfig).finally(() => setPendingEdits((count) => count - 1));
  };
  const save = (edit: WorkspaceEdit) => {
    if (edit.kind === "label") return queue(() => saveEdit(edit, latest.current));
    const setup = edit.kind === "overlay";
    if (!setup && saving) return;
    const dialogueBase = setup ? null : dialogue?.base;
    return queueEdit(() => saveEdit(edit, dialogueBase ?? latest.current));
  };
  const failSave = (error: unknown) => setFailure({ message: String(error), kind: "save" });
  const failUndo = (error: unknown) => toast(`Couldn’t undo that. ${String(error).replace(/^Error: /, "")}`, "warn");
  const loadNow = async () => {
    const now = await liveWorkspaces({ kind: "load" });
    accept(now);
    return now;
  };
  const undo = (task: (now: WorkspaceSnapshot) => Promise<unknown>) => void queueEdit(async () => { await task(await loadNow()); }).catch(failUndo);
  const saveEdit = async (edit: WorkspaceEdit, base: WorkspaceSnapshot | null, fail = failSave): Promise<boolean> => {
    if (!base) return false;
    setFailure(null);
    const gone = edit.kind === "remove" ? base.workspaces.find((row) => row.name === edit.name) : undefined;
    try {
      const next = await liveWorkspaces({ kind: "edit", edit, folder: base.folder, basedOn: base.revision });
      accept(next);
      if (edit.kind === "zones") {
        setAnnouncement("Layout saved.");
        return true;
      }
      if (edit.kind === "overlay") {
        setAnnouncement(edit.app ? "Overlay app saved." : "Overlay app turned off.");
        return true;
      }
      setDialogue((open) => open && edit.kind === "label" ? { ...open, base: next } : null);
      const name = edit.kind === "rename" || edit.kind === "remove" ? edit.target : edit.name;
      const index = next.workspaces.findIndex((row) => row.name === name);
      if (edit.kind === "create" || edit.kind === "rename") {
        if (index >= 0) setPage({ kind: "workspace", workspace: next.workspaces[index].name, index });
      } else if (edit.kind === "remove") {
        setPage((current) => current.kind !== "workspace" || current.workspace !== edit.name ? current
          : index >= 0 ? { kind: "workspace", workspace: next.workspaces[index].name, index } : DISPLAYS);
      }
      if (gone && edit.kind === "remove") offerRestore(gone, base.workspaces.indexOf(gone), workspaceBindings(base.tiling, gone), edit.target);
      if (edit.kind === "create") toast(`Created ${edit.name}`);
      else if (edit.kind === "rename") toast(`Renamed ${edit.name} to ${edit.target}`);
      else setAnnouncement(edit.kind === "reorder" ? `${edit.name} moved to position ${index + 1} of ${next.workspaces.length}.`
        : edit.kind === "addAction" ? "Action added."
          : edit.kind === "reorderAction" ? `Action moved to position ${edit.to + 1}.`
            : edit.kind === "removeAction" ? "Action removed."
              : "Workspace saved.");
      return true;
    } catch (error) {
      fail(error);
      return false;
    }
  };
  const runSteps = async (steps: WorkspaceEdit[], fail = failSave) => {
    for (const step of steps) if (!(await saveEdit(step, latest.current, fail))) return false;
    return true;
  };
  const saveSteps = (steps: WorkspaceEdit[]) => queueEdit(() => runSteps(steps));
  const offerRestore = (row: NamedWorkspace, index: number, keys: ReturnType<typeof workspaceBindings>, target: string | null) => {
    toast(`Removed ${row.name}.${target ? ` Its windows moved to ${target}, and stay there if you undo.` : ""}`, "ok", { label: "Undo", run: () => restore(row, index, keys) });
  };
  const restore = (row: NamedWorkspace, index: number, keys: ReturnType<typeof workspaceBindings>) => {
    const steps: WorkspaceEdit[] = [
      { kind: "create", name: row.name, label: row.label, color: row.color, displays: row.displays, position: index },
      ...(row.onlyWhenConnected ? [{ kind: "onlyWhenConnected" as const, name: row.name, on: true }] : []),
      ...(row.layout ? [{ kind: "layout" as const, name: row.name, layout: row.layout }] : []),
      ...row.enter.map((action) => ({ kind: "addAction" as const, name: row.name, trigger: "enter" as const, action })),
      ...row.leave.map((action) => ({ kind: "addAction" as const, name: row.name, trigger: "leave" as const, action })),
    ];
    if (row.zoneLayout || Object.keys(row.displayLayouts ?? {}).length) steps.push({
      kind: "zones",
      update: { layouts: [], levels: [
        { workspace: row.name, display: null, settings: { layout: row.layout ?? undefined, zoneLayout: row.zoneLayout ?? undefined } },
        ...Object.entries(row.displayLayouts ?? {}).map(([display, settings]) => ({ workspace: row.name, display, settings })),
      ] },
    });
    undo(async () => {
      if (await runSteps(steps, failUndo) && keys.length) await writeSettings((settings) => restoreBindings(settings, keys), undefined, failUndo);
    });
  };
  const savePreferred = (name: string, change: (displays: string[]) => string[], message: string) => {
    const row = rows.find((row) => row.name === name);
    if (!row || saving) return;
    void saveSteps([{ kind: "displays", name, displays: change(row.displays) }]).then((saved) => {
      const after = sameWorkspace(latest.current, row)?.displays;
      if (saved && after) toast(message, "ok", { label: "Undo", run: () => undo(async (now) => {
        const current = sameWorkspace(now, row);
        if (!current) return failUndo(`${name} has been removed.`);
        await runSteps([{ kind: "displays", name: current.name, displays: undoPreferences(current.displays, row.displays, after) }], failUndo);
      }) });
    });
  };
  const moveWorkspace = (name: string, target: Displays[number]) =>
    savePreferred(name, (displays) => preferring(displays, target, status.displays), `Moved ${name} to ${target.name}`);
  const removeAction = (edit: Extract<WorkspaceEdit, { kind: "removeAction" }>) => {
    const row = rows.find((row) => row.name === edit.name);
    const action = row?.[edit.trigger][edit.index];
    if (!row || !action || saving) return;
    const { name, trigger, index } = edit;
    void saveSteps([edit]).then((saved) => {
      if (saved) toast("Action removed", "ok", { label: "Undo", run: () => undo(async (now) => {
        const current = sameWorkspace(now, row);
        if (!current) return failUndo(`${name} has been removed.`);
        const last = current[trigger].length;
        await runSteps([
          { kind: "addAction", name: current.name, trigger, action },
          ...(index < last ? [{ kind: "reorderAction" as const, name: current.name, trigger, from: last, to: index }] : []),
        ], failUndo);
      }) });
    });
  };
  const manage = (action: Management) => queueEdit(async () => {
    setFailure((current) => current?.kind === "save" ? current : null);
    try {
      accept(await liveWorkspaces({ kind: "manage", action }));
      if (action === "disable" || action === "restore") tileLater(false);
      return true;
    } catch (error) {
      if (action === "enable" && String(error) === "conflict") {
        const status = await liveWorkspaces({ kind: "status" }).catch(() => null);
        toast(conflictNotice(status?.conflict ?? ""), "warn");
        void reload();
        return false;
      }
      const code = String(error);
      const access = latest.current?.status?.access;
      const message = code === "permissionRequired" && access && access !== "accessibility"
        ? (access === "gnomeExtension" ? "Window management needs Nimble’s GNOME extension, which is off. Turn it on in Settings or GNOME’s Extensions app." : "Window management needs your desktop, which isn’t answering Nimble. Nimble tries again every few seconds.")
        : MANAGEMENT_REFUSALS[code] ?? code;
      setFailure({ message, kind: "management" });
      return false;
    }
  }, false);
  const writeSettings = async (...[update, options, fail = failSave]: [...Parameters<SetupProps["save"]>, fail?: typeof failSave]) => {
    const base = latest.current;
    if (!base) return false;
    const current = base.tiling ?? {};
    const next = update(current, base);
    if (next === current) return true;
    setFailure(null);
    try {
      const { revision } = await saveTiling(next, base.revision, options?.checkLeaderRevision);
      accept({ ...base, tiling: next, revision });
      setAnnouncement("Configuration saved.");
      void reload();
      return true;
    } catch (error) {
      fail(error);
      return false;
    }
  };
  const saveSettings: SetupProps["save"] = (update, options) => queue(async () => {
    if (!options?.undo) return writeSettings(update, options);
    try {
      await loadNow();
    } catch (error) {
      failUndo(error);
      return false;
    }
    return writeSettings(update, options, failUndo);
  });
  const applyZones = (base: WorkspaceSnapshot, update: ZoneCommit, undo: ZoneCommit, place: string, done = `Applied zones for ${place}`) => queue(async () => {
    const persist = (snapshot: WorkspaceSnapshot, update: ZoneCommit) => liveWorkspaces({
      kind: "edit", edit: { kind: "zones", update }, folder: snapshot.folder, basedOn: snapshot.revision,
    });
    const next = await persist(base, update);
    accept(next);
    setAnnouncement("Zones saved.");
    toast(done, "ok", {
      label: "Undo",
      run: () => void queue(async () => {
        const now = await loadNow();
        const remaining = undoUnchanged(undo, next, now);
        if (!remaining.levels.length && !remaining.layouts.length) return failUndo("These zones have changed since.");
        accept(await persist(now, remaining));
        toast("Zone changes undone");
      }).catch(failUndo),
    });
  });
  const openTiling = () => openConfigFile("tiling").catch((e: unknown) => toast(String(e), "warn"));
  const codeButton = <button type="button" className="ws-link" onClick={() => void openTiling()}>Open configuration</button>;
  if (!snapshot) return <section className="ws-page ws-loading">
    <h1>Workspaces</h1>
    {loading ? <p role="status">Loading Workspaces…</p> : <div className="notice bad" role="alert">
      <Icon name="warn" />
      <div>{error} <button className="btn" type="button" onClick={() => void reload()}>Reload</button> {codeButton}</div>
    </div>}
  </section>;

  const { tiling, status } = snapshot;
  const macos = platform === "macos";
  const waylandLinux = platform === "linux" && host.wayland;
  const managed = status.ownership !== "unsupported";
  const editable = !saving && !snapshot.problem;
  const known = noteDisplays(status);
  const everyDisplay = allDisplays(status.displays, status.knownDisplays);
  const away = awayDisplays(known, status, tiling, rows, bar.status?.kept);
  const drawnBar = barShown ? bar.status : null;
  const mainDisplay = status.displays.find((display) => display.primary) ?? status.displays[0];
  const focusedId = status.workspaces?.find((workspace) => workspace.focused)?.displayId;
  const firstDisplay = status.displays.find((display) => display.id === focusedId) ?? mainDisplay;

  if (page.kind === "displays") {
    const exists = [...status.displays, ...away].some((display) => display.id === page.display);
    if (!exists && page.display !== (firstDisplay?.id ?? null)) setPage({ kind: "displays", display: firstDisplay?.id ?? null });
  }
  if (page.kind === "workspace") {
    const index = rows.findIndex((row) => row.name === page.workspace);
    const nearest = index >= 0 ? index : Math.min(page.index, rows.length - 1);
    if (nearest < 0) setPage(DISPLAYS);
    else if (index !== page.index) setPage({ kind: "workspace", workspace: rows[nearest].name, index: nearest });
  }

  const forgetBar = async (display: NotConnected) => {
    for (const id of keptIds(display, bar.status?.kept)) if (await bar.save({ forget: id }) === null) return false;
    return true;
  };
  const forgetDisplay = async (display: NotConnected) => {
    if (page.kind === "displays") goTo(DISPLAYS);
    const ids = [display.id, ...(display.otherIds ?? [])];
    const overrides = rows.flatMap((row) => ids.filter((id) => row.displayLayouts?.[id]).map((id) => ({ workspace: row.name, display: id, settings: {} })));
    const forgot = (!known.some((entry) => entry.id === display.id) || await manage({ forgetDisplay: display.id }))
      && (!(display.layout || display.gaps || display.zones || display.scrolling || display.mainAndStack) || await saveSettings((settings) => forgetRule(settings, display, known)))
      && (!display.bar || await forgetBar(display))
      && await saveSteps([
        ...(overrides.length ? [{ kind: "zones" as const, update: { layouts: [], levels: overrides } }] : []),
        ...rows.filter((row) => display.workspaces.includes(row.name)).map((row) => ({
          kind: "displays" as const, name: row.name, displays: withoutDisplay(row.displays, display, known, status),
        })),
      ]);
    if (forgot) toast(`Forgot ${display.name}`);
  };
  const removeKept = (display: NotConnected, part: KeptPart) => {
    const info = awayInfo(display);
    const displays = ruleDisplays(display);
    const rules = latest.current?.tiling?.displays ?? [];
    const rule = rules[ruleFor(rules, info, displays)];
    if (!rule) return;
    void saveSettings((settings) => part === "gaps" ? clearDisplayGaps(settings, info, displays)
      : part === "side windows" ? clearDisplayPeek(settings, info, displays)
      : part === "main area" ? clearDisplayMainAndStack(settings, info, displays) : setDisplayLayout(settings, info, displays, null))
      .then((saved) => {
        if (saved) toast(`Removed the ${part} for ${display.name}`, "ok", {
          label: "Undo", run: () => void saveSettings((settings) => restoreRule(settings, rule, KEPT_FIELDS[part]), { undo: true }),
        });
      });
  };
  const awayInfo = (display: NotConnected) => everyDisplay.find((entry) => entry.id === display.id)
    ?? { id: display.id, name: display.name, primary: false, workArea: { x: 0, y: 0, width: 1920, height: 1080 } };
  const ruleDisplays = (display: NotConnected) => everyDisplay.some((entry) => entry.id === display.id) ? everyDisplay : [...everyDisplay, awayInfo(display)];

  const refused = refusedChords(status.shortcutError).length;
  const keyCount = workspaceKeyCount(tiling, rows.map((row) => row.name))
    + windowCells().reduce((count, cell) => count + chordsFor(tiling, cell).length, 0);
  const hookCount = [tiling?.hooks?.deskChanged, tiling?.hooks?.focusChanged].filter((hook) => hook?.trim()).length;
  const failedHooks = EVENTS.filter(({ hook, field }) => tiling?.hooks?.[field]?.trim() && status.hooks?.[hook]?.ok === false).length;
  const ruleCount = rules.rules ? ruleRows(rules.rules, platform, installed).length + rules.rules.unlisted : 0;
  const blockedReleases = (status.pendingExclusionReleases ?? rules.rules?.pendingReleases ?? []).filter((release) => release.state === "blocked").length;
  const emptyRules = rules.rules?.problems.length ?? 0;
  // Count connected displays whose own layout differs from the shared one, not every saved rule.
  const layoutRules = tiling?.displays ?? [];
  const ownLayouts = status.displays.filter((display) => {
    const own = layoutRules[ruleFor(layoutRules, display, everyDisplay)]?.layout;
    return Boolean(own) && own !== (tiling?.layout ?? "tiles");
  }).length;
  const displaysEntry: MenuEntry = {
    page: "displays", icon: "display", title: "Displays",
    summary: [plural(status.displays.length, "display"), managed && status.tiledWindows !== undefined && plural(status.tiledWindows, "window")].filter(Boolean).join(" · "),
  };
  const entries: MenuEntry[] = [
    {
      page: "layout", icon: "tiles", title: "Layout and spacing",
      summary: !managed ? "Available with window management"
        : `${layoutTitle(tiling?.layout ?? "tiles")}${ownLayouts ? ` · ${plural(ownLayouts, "display differs", "displays differ")}` : (macos || status.capabilities?.animation) && tiling?.animation?.retile ? " · Animated" : ""}`,
    },
    { page: "themes", icon: "palette", title: "Themes", summary: themeText(bar.status) },
    ...(barShown ? [{ page: "widgets", icon: "widgets", title: "Widgets", summary: widgetsText(bar.status, widgetsSetUp) } as MenuEntry] : []),
    { page: "keys", icon: "key", title: "Keys", problem: !!status.shortcutError || !!status.serviceKeyError,
      summary: refused ? `${plural(refused, "key")} held by another app` : status.shortcutError ? "Keys are off" : status.serviceKeyError ? "Service keys are off" : keyCount ? `${keyCount} set` : "None set" },
    { page: "rules", icon: "exclude", title: "App rules", problem: blockedReleases > 0 || emptyRules > 0,
      summary: blockedReleases ? `${plural(blockedReleases, "window")} not released yet` : emptyRules ? `${plural(emptyRules, "rule matches", "rules match")} nothing` : ruleCount ? plural(ruleCount, "rule") : "No rules" },
    { page: "mouse", icon: "follow", title: "Mouse and trackpad", problem: !!status.moveDragRefused && !waylandLinux,
      summary: mouseSummary(tiling, status, macos, waylandLinux) },
    { page: "events", icon: "play", title: "Events", problem: failedHooks > 0, summary: failedHooks ? `${failedHooks} failed` : hookCount ? `${hookCount} set` : "None set" },
  ];

  const onRules = page.kind === "rules";
  const onBar = page.kind === "themes" || page.kind === "widgets" || page.kind === "displays";
  const saveState: SaveState = pendingSaves > 0 || bar.busy || settingsSaving ? "saving"
    : failure?.kind === "save" || (onRules && rules.saveFailed) || (onBar && bar.failed) ? "failed"
      : snapshot.problem || (onRules && rules.rules?.problem) ? "blocked" : "saved";
  const saveStatus = <SaveStatus state={saveState} />;
  const setupProps: SetupProps = { snapshot, disabled: !!snapshot.problem, save: saveSettings, saveError: failure?.kind === "save" ? failure.message : null, saveStatus };
  const steps = guideSteps(rows, tiling, macos || !!status.capabilities?.automation, bar.status?.enabled ?? true, barShown, highlight.enabled);
  const guiding = guideOpened || (!hideGuide && steps.some((step) => !step.done));
  const showGuide = () => {
    setGuideHidden(false);
    setHideGuide(false);
    setGuideOpened(true);
    goTo(DISPLAYS, GUIDE_ID);
  };
  const saveDisplay = snapshot.problem ? undefined : (update: Parameters<typeof saveSettings>[0]) => void saveSettings(update);

  const map = (selected: string | null, workspace?: string, options: Partial<DesktopMapProps> = {}) => (
    <DesktopMap key="map" status={status} rows={rows} tiling={tiling} selected={selected} workspace={workspace} bar={drawnBar} away={away} showAway={showAway} onOpen={openFromMap}
      onShowAway={(next) => {
        remember(SHOW_AWAY_KEY, String(next));
        setShowAway(next);
        if (!next && page.kind === "displays" && away.some((entry) => entry.id === page.display)) setPage({ kind: "displays", display: firstDisplay?.id ?? null });
      }}
      onMove={editable ? (name, id) => {
        const target = status.displays.find((screen) => screen.id === id);
        if (target) moveWorkspace(name, target);
      } : undefined} {...options} />
  );
  const themesMap = (selected: string | null, { onSelect, labels, off, bars, focus }: ThemeMapOptions) => map(selected, undefined, {
    onMove: undefined, shelf: false, labels, bareWhenOff: off, fitPage: false, tallest: THEMES_MAP_TALLEST, focus,
    ...(bars && drawnBar && { bar: { ...drawnBar, displays: drawnBar.displays.map((entry) => ({ ...entry, bars: bars[entry.id] ?? entry.bars })) } }),
    onOpen: (next) => onSelect && next.kind === "displays" && next.display ? onSelect(next.display) : openFromMap(next),
  });
  const displaysPage = (selected: string | null) => {
    const display = status.displays.find((entry) => entry.id === selected);
    const gone = display ? undefined : away.find((entry) => entry.id === selected);
    const shownAway = showAway ? away : [];
    const many = status.displays.length + shownAway.length > 1;
    const sub = many && [plural(status.displays.length, "display"), status.displays.length > 1 && mainDisplay && `${mainDisplay.name} is main`, shownAway.length > 0 && `${shownAway.length} not connected`].filter(Boolean).join(" · ");
    const name = display?.name ?? gone?.name;
    return (
      <div className="wp-page wp-map-page">
        <PageHead key="head" title="Displays" sub={sub} saveStatus={saveStatus} />
        {map(selected)}
        {guiding && <SetupChecklist steps={steps} canCreate={editable} onOpen={goTo} onCreate={create}
          onHide={() => { setGuideHidden(true); setHideGuide(true); setGuideOpened(false); requestAnimationFrame(() => focusOn(TITLE_ID)); }} />}
        {name !== undefined && <section className="wp-sel" aria-labelledby="ws-selected-display">
          <DisplayHead id="ws-selected-display" name={name} size={display && `${display.workArea.width} × ${display.workArea.height}`} tags={[
            ...(display?.primary ? [{ label: "Main" }] : []),
            ...(display?.builtIn ? [{ label: "Built-in" }] : []),
            ...(display && display.workArea.height > display.workArea.width ? [{ label: "Portrait" }] : []),
            ...(gone ? [{ label: "Not connected", warn: true }] : []),
          ]} />
          {display && <div className="wp-deck even" key={display.id}>
            <DisplayLayoutCard display={display} known={everyDisplay} rows={rows} status={status} tiling={tiling} save={saveDisplay} onOpen={openFromPage}
              openZones={(startOnDisplay) => setZoneEditor({ level: { workspace: null, display: display.id }, startOnDisplay })} />
            <DisplayGapsCard display={display} known={everyDisplay} tiling={tiling} save={saveDisplay} />
            {barShown && <DisplayBarCard display={display} bar={bar} flash={page.kind === "displays" && page.part === "bar" ? flash : 0} onOpen={openFromPage} />}
          </div>}
          {gone && <AwayDisplay key={gone.id} display={gone} info={awayInfo(gone)} known={ruleDisplays(gone)} rows={rows} tiling={tiling} placeOf={(row) => {
              const { hidden, label } = displayState(row, status);
              return hidden ? "Not connected" : `On ${label} for now`;
            }}
            editable={editable} editZones={everyDisplay.some((entry) => entry.id === gone.id) ? () => setZoneEditor({ level: { workspace: null, display: gone.id } }) : undefined}
            onStopPreferring={(workspace) => savePreferred(workspace, (displays) => withoutDisplay(displays, gone, known, status), `${workspace} no longer prefers ${gone.name}`)}
            onRemove={(part) => removeKept(gone, part)} onForget={() => void forgetDisplay(gone)} />}
        </section>}
      </div>
    );
  };
  const workspacePage = (index: number) => {
    const row = rows[index];
    const at = displayState(row, status);
    const display = at.display;
    const shown = display?.id ?? null;
    const own = shown ? row.displayLayouts?.[shown]?.layout : undefined;
    const ruled = displayLayout(tiling, display, everyDisplay);
    const blocked = saving ? "Wait for the current change to finish." : snapshot.problem ? "Fix the configuration before switching." : undefined;
    return (
      <div className="wp-page wp-map-page">
        <WorkspaceHead key="head" row={row} plate={workspaceLabels(rows)[index]} index={index} total={rows.length} status={status} saveStatus={saveStatus} blocked={blocked}
          edit={(edit) => void save(edit)} rename={() => openDialog({ kind: "rename", row })} remove={() => openDialog({ kind: "remove", row })}
          switchTo={() => void manage({ switch: row.name })} />
        {at.hidden ? map(null) : map(shown, row.name)}
        <WorkspaceCards key={row.name} row={row} rows={rows} index={index} status={status} benches={snapshot.benches} disabled={!editable}
          displayLayout={ruled.layout} zoneResolution={resolveZones({ workspace: row.name, display: shown }, tiling, rows, everyDisplay)}
          trail={[
            { name: "Default", layout: tiling?.layout ?? "tiles", open: { kind: "layout" } },
            ...(display ? [{ name: display.name, layout: ruled.own ? ruled.layout : undefined, open: { kind: "displays" as const, display: display.id } }] : []),
            { name: row.name, layout: row.layout ?? undefined },
            ...(own && display ? [{ name: `${row.name} on ${display.name}`, layout: own }] : []),
          ]}
          away={row.displays.length === 1 ? away.find((entry) => entry.workspaces.includes(row.name)) : undefined} known={known} edit={save} removeAction={removeAction} onOpen={openFromPage}
          onPreferHere={() => display && savePreferred(row.name, (displays) => preferring(displays, display, status.displays), `${row.name} also prefers ${display.name}`)} onForget={forgetDisplay}
          openZones={(scope) => setZoneEditor({ level: { workspace: row.name, display: scope === "display" && shown && row.displayLayouts?.[shown] ? shown : null }, shown: shown ?? undefined })}
          keyDigit={macos || status.capabilities?.automation ? {
            value: workspaceKey(tiling, row.name, modifiers),
            free: freeDigits(tiling, snapshot.leaderKeys, platform, row.name, modifiers).filter((digit) => digit === row.label || !rows.some((other) => other.label === digit)),
            modifiers,
            label: row.label ? {
              key: row.label, set: hasKeys(tiling, row.name, row.label, modifiers), blocker: keyBlocker(tiling, snapshot.leaderKeys, platform, row.name, row.label, modifiers),
            } : null,
            onChange: (digit) => void saveSettings((settings) => (digit ? bindKey(settings, row.name, digit, modifiers) : unbindKey(settings, row.name))),
          } : undefined} />
      </div>
    );
  };
  const currentPage = () => {
    switch (page.kind) {
      case "displays": return displaysPage(page.display);
      case "workspace": return rows[page.index] ? workspacePage(page.index) : null;
      case "layout": return <LayoutPage {...setupProps} away={away} onOpen={openFromPage} openZones={() => setZoneEditor({ level: DEFAULT_LEVEL })}
        />;
      case "widgets": if (barShown) return <WidgetsPage key={page.open ? `${page.open} ${answered}` : page.display ?? ""} bar={bar} connected={status.displays} saveStatus={saveStatus} display={page.display} open={page.open} map={themesMap} />;
        // A desktop without the Workspace bar has no Widgets page; Themes is the nearest one.
        return <ThemesPage bar={bar} connected={status.displays} saveStatus={saveStatus} map={themesMap} away={showAway ? away : []} />;
      case "themes": return <ThemesPage key={page.display ?? ""} bar={bar} connected={status.displays} saveStatus={saveStatus} display={page.display} map={themesMap} away={showAway ? away : []} />;
      case "keys": return <KeysPage {...setupProps} />;
      case "rules": return <AppRulesPage state={rules} platform={platform} fromWindow={page.from}
        workspaces={snapshot.workspaces.map((workspace) => ({ id: workspace.id ?? workspace.name, name: workspace.name }))} overlay={snapshot.overlay} status={status} saveStatus={saveStatus}
        editable={!snapshot.problem} busy={saving} onOverlay={async (app) => (await save({ kind: "overlay", app })) ?? false}
        onRecover={() => void manage("recover")} onRetry={() => void manage("retryRelease")} onCode={() => void openTiling()} />;
      case "events": return <EventsPage {...setupProps} onOpen={openFromPage} />;
      case "mouse": return <MousePage {...setupProps} />;
    }
  };
  const menu = (icons: boolean, fold?: ReactNode) => (
    <WorkspaceMenu page={page} rows={rows} status={status} displays={displaysEntry} entries={entries} icons={icons} fold={fold} editable={editable}
      onOpen={openPage} onCreate={create} onReorder={async (name, position) => (await save({ kind: "reorder", name, position })) ?? false} />
  );

  return (
    <div className="ws-page" {...keepFocus}>
      <ManagementStrip status={status} empty={!rows.length} busy={saving} manage={(action) => void manage(action)}
        openCode={() => void openTiling()} openKeys={() => goTo({ kind: "keys" })} showGuide={showGuide} />
      {(snapshot.problem || error || (failure && !dialogue)) && <div role="alert" className="notice bad">
        <Icon name="warn" />
        <div>{failure?.message ?? snapshot.problem ?? error} <button type="button" className="btn" onClick={() => { setFailure(null); void reload(); focusOn(TITLE_ID); }}>Reload</button> {codeButton}</div>
      </div>}
      {snapshot.notice && snapshot.notice !== dismissedNotice && <div role="alert" className="notice warn">
        <Icon name="warn" />
        <div>{snapshot.notice} <button type="button" className="btn" onClick={() => { setDismissedNotice(snapshot.notice); focusOn(TITLE_ID); }}>Dismiss</button></div>
      </div>}
      {snapshot.upgraded && snapshot.upgradeError ? <div role="alert" className="notice bad">
        <Icon name="warn" />
        <div>
          Nimble is using your previous built-in Workspaces but couldn’t save them to the configuration yet. {snapshot.upgradeError}{" "}
          <button type="button" className="btn" onClick={() => void reload()}>Try again</button> {codeButton}
        </div>
      </div> : snapshot.upgraded && !upgradeDismissed && <div className="notice info">
        <Icon name="info" />
        <div>
          Your previous built-in Workspaces were saved to your configuration. {codeButton}{" "}
          <button type="button" className="btn" onClick={() => { remember(UPGRADE_DISMISSED_KEY, "true"); setUpgradeDismissed(true); focusOn(TITLE_ID); }}>Dismiss</button>
        </div>
      </div>}
      <div className="ws-announcement" role="status">{announcement}</div>
      {platform === "linux" && host.bar?.unavailable && <p className="notice info" role="note"><Icon name="info" /><span>{host.bar.unavailable}</span></p>}
      <PanelRow panel="workspaces" compact={compact} first={compact ? menu(true) : (fold) => menu(false, fold)} folded={menu(true)}
        second={<article ref={main} className="wp-main" data-fit={fit} aria-label="Open page">{currentPage()}</article>} />
      {zoneEditor && <ZoneEditor target={zoneEditor} snapshot={snapshot} onApply={applyZones} onReload={() => void reload()} onClose={() => setZoneEditor(null)}
        onSaveDragKeys={macos || status.capabilities?.drag ? (keys) => saveSettings((current) => ({ ...current, ...keys })) : undefined} />}
      {dialogue && <WorkspaceDialog dialogue={dialogue.value} snapshot={dialogue.base} saving={saving} error={failure?.message ?? null} modifiers={modifiers}
        onSave={(edit) => void save(edit)} onKeys={(name, digit) => void saveSettings((settings, base) => base.workspaces.some((row) => row.name === name) ? bindKey(settings, name, digit, modifiers) : settings)} onClose={() => { setDialogue(null); setFailure(null); }}
        onReload={() => { setDialogue(null); setFailure(null); void reload(); }} onRecover={async () => { if (await manage("recover")) setFailure(null); }} />}
    </div>
  );
}
