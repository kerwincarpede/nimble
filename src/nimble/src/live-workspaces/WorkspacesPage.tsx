import { useCallback, useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Icon } from "../app/icons";
import { keyLabel } from "../app/keys";
import { showsBar, useHost } from "../app/platform";
import { useInstalledApps } from "../workspace/apps";
import PanelRow from "../leader/PanelRow";
import WorkspaceRail, { type RailEntry } from "./WorkspaceRail";
import { remember, remembered } from "../leader/storage";
import { openConfigFile } from "../runtime/editor";
import { useToast } from "../app/toast";
import { useNarrowerThan } from "../app/useNarrowerThan";
import AppRulesPanel from "./AppRules";
import { SHORT_RULE_NAMES, ruleRows } from "./ruleModel";
import { liveWorkspaces, saveTiling, type Management, type NamedWorkspace, type WorkspaceEdit, type WorkspaceSnapshot } from "./api";
import EventsSetup from "./EventsSetup";
import { bindDigit, chordsFor, freeDigits, switchDigit, unbindDigit, windowCells } from "./keyBindings";
import KeysSetup from "./KeysSetup";
import LayoutSetup from "./LayoutSetup";
import ManagementStrip from "./ManagementStrip";
import { conflictNotice } from "./managementState";
import type { SetupProps } from "./SetupControls";
import SpacingSetup from "./SpacingSetup";
import WorkspaceDialog, { type WorkspaceDialogue } from "./WorkspaceDialog";
import WorkspaceInspector, { WorkspaceStatus } from "./WorkspaceInspector";
import { useAppRules } from "./useAppRules";
import { useWorkspaceSnapshot } from "./useWorkspaceSnapshot";
import { displayPreference, displayState, plateStyle, reorderHint } from "./presentation";
import { displayLayout } from "./map/layout";
import DesktopMap from "./map/DesktopMap";
import MapPane from "./map/Panes";
import Guide from "./map/Guide";
import { guideHidden, guideSteps, setGuideHidden } from "./map/guideSteps";
import { rememberSelection, rememberedSelection, type Selection as MapSelectionAll } from "./selection";
import { barSettings } from "../bar/api";
import { forgetRule, notConnected, noteDisplays, type NotConnected } from "./map/remembered";
import { hiddenReadings, type Reading } from "./map/readings";
import type { ZoneCommit } from "./zones/commit";
import ZoneEditor, { type ZoneEditorTarget } from "./zones/ZoneEditor";
import { DEFAULT_LEVEL, layoutTitle, levelSettings, resolveZones } from "./zones/settings";
import type { ZoneLayout } from "./zones/presets";
import { allDisplays } from "./tiling";
import "./workspaces.css";
import "./map/map.css";
import "./setup.css";

type SetupPage = "layout" | "keys" | "rules" | "spacing" | "events";
type MapSelection = Exclude<MapSelectionAll, { kind: "workspace" } | { kind: "setup" }>;
type Selection = { workspace: string; index: number } | { setup: SetupPage } | { map: MapSelection } | null;

type Start = "rules" | "bar" | "focus" | null;

function initialSelection(start: Start): Selection {
  if (start === "bar") return { map: { kind: "bar", display: null } };
  if (start === "focus") return { map: { kind: "focus" } };
  if (start) return { setup: start };
  const saved = rememberedSelection();
  if (!saved || saved.kind === "workspace" || saved.kind === "desktop") return null;
  if (saved.kind === "setup") return { setup: saved.page };
  return { map: saved };
}

function asMapSelection(selection: Selection): MapSelectionAll {
  if (!selection) return { kind: "desktop" };
  if ("workspace" in selection) return { kind: "workspace", ...selection };
  if ("setup" in selection) return { kind: "setup", page: selection.setup === "spacing" ? "layout" : selection.setup };
  return selection.map;
}

const UPGRADE_DISMISSED_KEY = "nimble.workspaces.upgradeNoticeDismissed";

export default function WorkspacesPage({ start = null }: {
  /** Opens with App rules, the bar (the bar's request or a saved Bar view) or the focus highlight (a saved Focus view) selected. */
  start?: Start;
} = {}) {
  const host = useHost();
  const { platform, wayland } = host;
  const barShown = showsBar(host);
  const { snapshot, loading, error, accept: show, reload } = useWorkspaceSnapshot();
  const installed = useInstalledApps();
  const [selection, setSelection] = useState<Selection>(() => initialSelection(start));
  const [barOn, setBarOn] = useState(true);
  const [barKept, setBarKept] = useState<string[]>([]);
  const [hidden, setHidden] = useState<Record<string, Reading[]>>({});
  const [barRevision, setBarRevision] = useState(0);
  const [hideGuide, setHideGuide] = useState(guideHidden);
  const [moved, setMoved] = useState<{ name: string; from: string; to: string } | null>(null);
  const [removed, setRemoved] = useState<{ row: NamedWorkspace; index: number; digit: string | null; target: string | null } | null>(null);
  const [cursor, setCursor] = useState<number | null>(null);
  const [dialogue, setDialogue] = useState<{ value: WorkspaceDialogue; base: WorkspaceSnapshot } | null>(null);
  const [zoneEditor, setZoneEditor] = useState<ZoneEditorTarget | null>(null);
  const [pendingEdits, setPendingEdits] = useState(0);
  const saving = pendingEdits > 0;
  const [failure, setFailure] = useState<{ message: string; kind: "save" | "management" } | null>(null);
  const [pendingSaves, setPendingSaves] = useState(0);
  const [announcement, setAnnouncement] = useState("");
  const toast = useToast();
  const compact = useNarrowerThan(860);
  const [detail, setDetail] = useState(!!start);
  const list = useRef<HTMLDivElement>(null);
  const railNav = useRef<HTMLElement>(null);
  const setupButtons = useRef<Partial<Record<RailEntry["page"], HTMLButtonElement | null>>>({});
  const latest = useRef<WorkspaceSnapshot | null>(null);
  const saves = useRef<Promise<unknown>>(Promise.resolve());
  const queue = useCallback(<T,>(task: () => Promise<T>, writesConfig = true) => {
    if (writesConfig) setPendingSaves((count) => count + 1);
    const run = saves.current.catch(() => {}).then(task);
    saves.current = run;
    return writesConfig ? run.finally(() => setPendingSaves((count) => count - 1)) : run;
  }, []);
  const backButton = useRef<HTMLButtonElement>(null);
  const drag = useRef<string | null>(null);
  const [dropIndex, setDropIndex] = useState<number | null>(null);
  const [upgradeDismissed, setUpgradeDismissed] = useState(() => remembered(UPGRADE_DISMISSED_KEY) === "true");
  const [dismissedNotice, setDismissedNotice] = useState<string | null>(null);
  const id = useId();
  const inspector = useRef<HTMLElement>(null);
  const paneKey = selection && "workspace" in selection ? `workspace ${selection.workspace}` : JSON.stringify(selection);
  useEffect(() => {
    if (inspector.current) inspector.current.scrollTop = 0;
  }, [paneKey]);

  useEffect(() => {
    if (compact && detail) backButton.current?.focus();
  }, [compact, detail]);

  // Bar settings kept for unplugged displays change as displays come and go.
  const connectedIds = (snapshot?.status.displays ?? []).map((display) => display.id).sort().join("\n");
  useEffect(() => {
    if (!barShown) return;
    let gone = false;
    void barSettings().then((settings) => {
      if (gone) return;
      setBarOn(settings.enabled);
      setBarKept(settings.kept ?? []);
      setHidden(hiddenReadings(settings.displays ?? []));
    }).catch(() => {});
    return () => { gone = true; };
  }, [barShown, barRevision, connectedIds]);
  useEffect(() => {
    // Map parts are kept across reloads; a Workspace or Behaviour entry opens as it does today.
    rememberSelection(selection && "map" in selection ? selection.map : null);
  }, [selection]);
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

  const rows = snapshot?.workspaces ?? [];
  const paneMap = selection && "map" in selection ? selection.map : !selection && rows.length ? { kind: "desktop" as const } : null;
  let selected = -1;
  if (selection && "workspace" in selection) {
    selected = rows.findIndex((row) => row.name === selection.workspace);
    if (selected < 0) {
      selected = Math.min(selection.index, rows.length - 1);
      setSelection(selected >= 0 ? { workspace: rows[selected].name, index: selected } : null);
      setCursor(selected >= 0 ? selected : null);
      if (selected < 0) setDetail(false);
    } else if (selected !== selection.index) {
      setSelection({ ...selection, index: selected });
      if (cursor === selection.index) setCursor(selected);
    }
  }
  const active = Math.min(cursor ?? Math.max(selected, 0), rows.length - 1);
  const back = () => {
    setDetail(false);
    requestAnimationFrame(() => {
      const inRail = railNav.current?.querySelector<HTMLElement>('[aria-pressed="true"], [aria-current="page"]') ?? railNav.current?.querySelector<HTMLElement>("button");
      (compact ? inRail : selection && "setup" in selection ? setupButtons.current[selection.setup] : list.current)?.focus();
    });
  };
  const open = (index: number) => {
    setCursor(index);
    setSelection({ workspace: rows[index].name, index });
    setDetail(true);
  };
  const openDialog = (value: WorkspaceDialogue) => {
    if (!snapshot) return;
    setFailure(null);
    setDialogue({ value, base: snapshot });
  };
  const select = (value: MapSelectionAll) => {
    if (value.kind === "workspace") {
      const index = rows.findIndex((row) => row.name === value.workspace);
      if (index >= 0) open(index);
      return;
    }
    if (value.kind === "setup") return showSetup(value.page);
    setSelection(value.kind === "desktop" ? null : { map: value });
    setDetail(value.kind !== "desktop");
  };
  const selectInInspector = (value: MapSelectionAll) => {
    select(value);
    if (!compact || detail) requestAnimationFrame(() => inspector.current?.focus());
  };
  const showSetup = (page: SetupPage, focusId?: string) => {
    setSelection({ setup: page });
    setDetail(true);
    if (focusId) requestAnimationFrame(() => document.getElementById(focusId)?.focus());
  };

  const queueEdit = (task: () => Promise<void>, writesConfig = true) => {
    setPendingEdits((count) => count + 1);
    return queue(task, writesConfig).finally(() => setPendingEdits((count) => count - 1));
  };
  const save = (edit: WorkspaceEdit) => {
    const setup = edit.kind === "overlay";
    if (!setup && saving) return;
    const dialogueBase = setup ? null : dialogue?.base;
    return queueEdit(() => saveEdit(edit, dialogueBase ?? latest.current));
  };
  const saveEdit = async (edit: WorkspaceEdit, base: WorkspaceSnapshot | null, selectWorkspace = true) => {
    if (!base) return;
    setFailure(null);
    const gone = edit.kind === "remove" ? base.workspaces.find((row) => row.name === edit.name) : undefined;
    try {
      const next = await liveWorkspaces({ kind: "edit", edit, folder: base.folder, basedOn: base.revision });
      accept(next);
      if (gone && edit.kind === "remove") {
        setRemoved({ row: gone, index: base.workspaces.indexOf(gone), digit: switchDigit(base.tiling, gone.name), target: edit.target });
        setMoved(null);
      }
      if (edit.kind === "zones") return;
      if (edit.kind === "overlay") {
        setAnnouncement(edit.app ? "Overlay app saved." : "Overlay app turned off.");
        return;
      }
      setDialogue(null);
      const name = edit.kind === "rename" ? edit.target : edit.kind === "remove" ? edit.target : edit.name;
      const index = next.workspaces.findIndex((row) => row.name === name);
      if (selectWorkspace) {
        setSelection((current) => {
          if (current && "setup" in current && edit.kind !== "create" && edit.kind !== "rename") return current;
          return index >= 0 ? { workspace: next.workspaces[index].name, index } : null;
        });
        setCursor(index >= 0 ? index : null);
      }
      if (edit.kind === "create" || edit.kind === "rename") setDetail(true);
      if (edit.kind === "remove" && !next.workspaces.length) setDetail(false);
      if (edit.kind === "create") toast(`Created ${edit.name}`);
      else if (edit.kind === "rename") toast(`Renamed ${edit.name} to ${edit.target}`);
      else setAnnouncement(edit.kind === "reorder" ? `${edit.name} moved to position ${index + 1} of ${next.workspaces.length}.`
        : edit.kind === "addAction" ? "Action added."
          : edit.kind === "reorderAction" ? `Action moved to position ${edit.to + 1}.`
            : edit.kind === "removeAction" ? "Action removed."
              : "Workspace saved.");
    } catch (error) {
      setFailure({ message: String(error), kind: "save" });
    }
  };
  const restore = (gone: NonNullable<typeof removed>) => {
    setRemoved(null);
    const { row, index, digit } = gone;
    const steps: WorkspaceEdit[] = [
      { kind: "create", name: row.name, color: row.color, display: row.display, position: index },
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
    void queueEdit(async () => {
      for (const step of steps) await saveEdit(step, latest.current);
    }).then(() => {
      if (digit) void saveSettings((settings) => bindDigit(settings, row.name, digit));
    });
  };
  const manage = (action: Management) => queueEdit(async () => {
    setFailure((current) => current?.kind === "save" ? current : null);
    try {
      accept(await liveWorkspaces({ kind: "manage", action }));
    } catch (error) {
      if (action === "enable" && String(error) === "conflict") {
        const status = await liveWorkspaces({ kind: "status" }).catch(() => null);
        toast(conflictNotice(status?.conflict ?? ""), "warn");
        void reload();
        return;
      }
      setFailure({ message: String(error), kind: "management" });
    }
  }, false);
  const saveSettings: SetupProps["save"] = (update, options) => queue(async () => {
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
      setFailure({ message: String(error), kind: "save" });
      return false;
    }
  });
  const applyZones = (base: WorkspaceSnapshot, update: ZoneCommit, undo: ZoneCommit, place: string, done = `Applied zones for ${place}.`) => queue(async () => {
    const persist = (snapshot: WorkspaceSnapshot, update: ZoneCommit) => liveWorkspaces({
      kind: "edit", edit: { kind: "zones", update }, folder: snapshot.folder, basedOn: snapshot.revision,
    });
    const next = await persist(base, update);
    accept(next);
    setAnnouncement("Zones saved.");
    toast(done, "ok", {
      label: "Undo",
      run: () => void queue(async () => {
        accept(await persist(next, undo));
        toast("Zone changes undone.");
      }).catch((error: unknown) => toast(String(error), "warn")),
    });
  });
  const applyZoneLayout = (layout: ZoneLayout, workspace: string | null) => {
    const base = latest.current;
    if (!base) return;
    const level = { workspace, display: null };
    const before = levelSettings(level, base.tiling, base.workspaces, allDisplays(base.status.displays, base.status.knownDisplays));
    void applyZones(base,
      { layouts: [], levels: [{ ...level, settings: { layout: "zones", zoneLayout: layout.id } }] },
      { layouts: [], levels: [{ ...level, settings: { layout: before.layout, zoneLayout: before.zoneLayout } }] },
      workspace ?? "every Workspace").catch((error: unknown) => toast(String(error), "warn"));
  };
  const deleteZoneLayout = (layout: ZoneLayout) => {
    const base = latest.current;
    if (!base) return;
    void applyZones(base, { layouts: [{ id: layout.id, value: null }], levels: [] },
      { layouts: [{ id: layout.id, value: layout }], levels: [] }, layout.name, `Deleted ${layout.name}.`)
      .catch((error: unknown) => toast(String(error), "warn"));
  };
  const reorder = (name: string, position: number) => {
    if (!saving && position >= 0 && position < rows.length && rows[position].name !== name) void save({ kind: "reorder", name, position });
  };

  const onListKey = (event: KeyboardEvent) => {
    if (event.key === "Enter") {
      event.preventDefault();
      open(active);
      return;
    }
    const step = event.key === "ArrowUp" ? -1 : event.key === "ArrowDown" ? 1 : 0;
    if (!step) return;
    event.preventDefault();
    const next = Math.max(0, Math.min(rows.length - 1, active + step));
    if (event.altKey) reorder(rows[active].name, next);
    else {
      setCursor(next);
      document.getElementById(`${id}-${next}`)?.scrollIntoView?.({ block: "nearest" });
    }
  };

  const openTiling = () => openConfigFile("tiling").catch((e: unknown) => toast(String(e), "warn"));
  const codeButton = <button type="button" className="ws-link" onClick={() => void openTiling()}>Open configuration</button>;
  if (!snapshot) return <section className="ws-page ws-loading">
    <h1>Workspaces</h1>
    {loading ? <p role="status">Loading Workspaces…</p> : <div className="notice bad" role="alert">
      <Icon name="warn" />
      <div>{error} <button className="btn" type="button" onClick={() => void reload()}>Reload</button> {codeButton}</div>
    </div>}
  </section>;

  const tiling = snapshot.tiling;
  const steps = guideSteps(rows, tiling, platform === "macos", barOn, barShown);
  const guiding = !hideGuide && steps.some((step) => !step.done);
  const known = noteDisplays(snapshot.status);
  const away = notConnected(known, snapshot.status, tiling, rows, barKept);
  const forgetDisplay = (display: NotConnected) => {
    void manage({ forgetDisplay: display.id });
    if (display.layout || display.gaps || display.zones) void saveSettings((settings) => forgetRule(settings, display, known));
    if (display.bar) {
      setBarKept((kept) => kept.filter((id) => id !== display.id));
      void barSettings({ forget: display.id }).then((settings) => setBarKept(settings.kept ?? [])).catch((error: unknown) => toast(String(error), "warn"));
    }
    const overrides = rows.filter((row) => row.displayLayouts?.[display.id]);
    if (overrides.length) void queueEdit(() => saveEdit({ kind: "zones", update: { layouts: [],
      levels: overrides.map(({ name }) => ({ workspace: name, display: display.id, settings: {} })),
    } }, latest.current, false));
    for (const name of display.workspaces) void queueEdit(() => saveEdit({ kind: "display", name, display: "" }, latest.current, false));
    selectInInspector({ kind: "disconnected" });
    toast(`Forgot ${display.name}`);
  };
  const keyCount = rows.reduce((count, row) => count + chordsFor(tiling, { kind: "switch", workspace: row.name }).length
    + chordsFor(tiling, { kind: "send", workspace: row.name }).length, 0)
    + (["previous", "next", "back"] as const).reduce((count, kind) => count + chordsFor(tiling, { kind }).length, 0)
    + windowCells().reduce((count, cell) => count + chordsFor(tiling, cell).length, 0);
  const hookCount = [tiling?.hooks?.deskChanged, tiling?.hooks?.focusChanged].filter((hook) => hook?.trim()).length;
  const failedHooks = Object.values(snapshot.status.hooks ?? {}).filter((result) => result && !result.ok).length;
  const ruleCount = rules.rules ? ruleRows(rules.rules, platform, installed).length : null;
  const managed = snapshot.status.ownership !== "unsupported";
  const setupEntries: RailEntry[] = [
    { page: "keys", icon: "key", title: "Keys", summary: keyCount ? `${keyCount} set` : "None set" },
    {
      page: "layout",
      icon: "config",
      title: "Layout and spacing",
      summary: managed
        ? `${layoutTitle(tiling?.layout ?? "tiles")}${(platform === "macos" || snapshot.status.capabilities?.animation) && tiling?.animation?.retile ? " · Animated" : ""}${tiling?.displays?.length ? ` · ${tiling.displays.length} ${tiling.displays.length === 1 ? "display" : "displays"} with their own` : ""}`
        : "Available with window management",
    },
    { page: "focus", icon: "capture", title: "Focus highlight", summary: "Style and visibility" },
    { page: "rules", icon: "exclude", title: "App rules", summary: ruleCount === null ? `${SHORT_RULE_NAMES.float} and ${SHORT_RULE_NAMES.exclude}` : ruleCount === 0 ? "No rules" : `${ruleCount} ${ruleCount === 1 ? "rule" : "rules"}` },
    { page: "events", icon: "play", title: "Events", summary: failedHooks ? `${failedHooks} failed` : hookCount ? `${hookCount} set` : "None set" },
  ];
  const inAppRules = selection && "setup" in selection && selection.setup === "rules";
  const saveFailed = failure?.kind === "save" || (inAppRules && rules.saveFailed);
  const saveBlocked = !!snapshot.problem || (inAppRules && !!rules.rules?.problem);
  let saveMessage = "Changes save as you go.";
  if (pendingSaves > 0) saveMessage = "Saving…";
  else if (saveFailed) saveMessage = "Changes not saved.";
  else if (saveBlocked) saveMessage = "Saving unavailable.";
  const saveStatus = <p className={`ws-save ${pendingSaves === 0 && (saveFailed || saveBlocked) ? "ws-warn" : "ws-muted"}`} role="status">{saveMessage}</p>;
  const setupProps: SetupProps = { snapshot, disabled: !!snapshot.problem, save: saveSettings, saveStatus };
  const setupPage = (page: SetupPage) => {
    switch (page) {
      case "layout":
      case "spacing": return <>
        <LayoutSetup {...setupProps}
          openZones={() => setZoneEditor({ level: DEFAULT_LEVEL })}
          applyZoneLayout={applyZoneLayout} deleteZoneLayout={deleteZoneLayout}
          openSpacing={() => document.getElementById("ws-accordion-title")?.focus()}
          openAppRules={() => showSetup("rules", "ws-rules-title")}
          openWindowKeys={() => showSetup("keys", "ws-window-keys-title")} />
        {managed && <SpacingSetup {...setupProps} saveStatus={null} />}
      </>;
      case "keys": return <KeysSetup {...setupProps} />;
      case "rules": return <AppRulesPanel state={rules} platform={platform} overlay={snapshot.overlay} status={snapshot.status} saveStatus={saveStatus}
        editable={!snapshot.problem} busy={saving} onOverlay={(app) => void save({ kind: "overlay", app })}
        onRecover={() => void manage("recover")} onRetry={() => void manage("retryRelease")} onCode={() => void openTiling()} />;
      case "events": return <EventsSetup {...setupProps} openWorkspace={(name) => {
        const index = rows.findIndex((row) => row.name === name);
        if (index >= 0) open(index);
      }} />;
    }
  };

  const listHint = rows.length > 1 ? reorderHint(platform) : undefined;
  const currentSetup = selection && "setup" in selection ? (selection.setup === "spacing" ? "layout" : selection.setup) : paneMap?.kind === "focus" ? "focus" : null;
  const openEntry = (page: RailEntry["page"]) => page === "focus" ? select({ kind: "focus" }) : showSetup(page);
  const rail = (narrow: boolean) => <WorkspaceRail rows={rows} selected={selected} current={currentSetup} entries={setupEntries}
    canCreate={!saving && !snapshot.problem} onOpen={open} onSetup={openEntry} onCreate={() => openDialog({ kind: "create" })} navRef={narrow ? railNav : undefined} />;
  const drawList = (fold: ReactNode) => (
    <aside className="ws-list-pane" hidden={compact && detail}>
      <header className="ws-list-head">
        <h1>Workspaces</h1>
        <button type="button" className="btn ink" disabled={saving || !!snapshot.problem} onClick={() => openDialog({ kind: "create" })}>New</button>
        {fold}
      </header>
      <p className="ws-muted">{rows.length === 0 ? "No Workspaces yet" : `${rows.length} ${rows.length === 1 ? "Workspace" : "Workspaces"}`}</p>
      {rows.length > 0 ? (
        <div ref={list} className="ws-list" role="listbox" aria-label="Workspaces" aria-description={listHint} tabIndex={0} aria-activedescendant={`${id}-${active}`} onKeyDown={onListKey}>
          {rows.map((row, index) => {
            const switchKey = row.keys.find((key) => key.scope === "direct" && /^(workspace|desk)-switch\s/.test(key.command));
            return (
              <div key={row.name} id={`${id}-${index}`} className={`ws-row${dropIndex === index ? " drop" : ""}`}
                role="option" aria-selected={selected === index} data-cursor={active === index} draggable={!saving && !snapshot.problem}
                onClick={() => { list.current?.focus(); open(index); }}
                onDragStart={(event) => { drag.current = row.name; event.dataTransfer.effectAllowed = "move"; event.dataTransfer.setData("text/plain", row.name); }}
                onDragOver={(event) => { if (drag.current) { event.preventDefault(); setDropIndex(index); } }}
                onDrop={(event) => { event.preventDefault(); if (drag.current) reorder(drag.current, index); drag.current = null; setDropIndex(null); }}
                onDragEnd={() => { drag.current = null; setDropIndex(null); }}>
                <span className="ws-plate" style={plateStyle(row.color, index)}>{index + 1}</span>
                <span className="ws-row-text"><strong>{row.name}</strong><small><WorkspaceStatus row={row} status={snapshot.status} /></small></span>
                {switchKey && <kbd className="kc xs">{keyLabel(switchKey.chord, platform)}</kbd>}
              </div>
            );
          })}
        </div>
      ) : <button type="button" className="ws-add" disabled={saving || !!snapshot.problem} onClick={() => openDialog({ kind: "create" })}>+ Add a Workspace <small>Name, colour and display</small></button>}
      {listHint && <small className="ws-muted" aria-hidden="true">{listHint}</small>}
      <section className="ws-setup">
        <h2>Behaviour</h2>
        {setupEntries.map(({ page, icon, title, summary }) => (
          <button key={page} type="button" className="ws-row" aria-current={currentSetup === page ? "page" : undefined}
            ref={(element) => { setupButtons.current[page] = element; }} onClick={() => openEntry(page)}>
            <Icon name={icon} /><span className="ws-row-text"><strong>{title}</strong><small>{summary}</small></span><Icon name="chev" />
          </button>
        ))}
      </section>
    </aside>
  );

  return (
    <div className="ws-page">
      <ManagementStrip status={snapshot.status} empty={!rows.length} busy={saving} manage={(action) => void manage(action)}
        openCode={() => void openTiling()} openKeys={() => showSetup("keys")}
        showGuide={() => { setGuideHidden(false); setHideGuide(false); setSelection({ map: { kind: "guide" } }); setDetail(true); }} />
      {(snapshot.problem || error || (failure && !dialogue)) && <div role="alert" className="notice bad">
        <Icon name="warn" />
        <div>{failure?.message ?? snapshot.problem ?? error} <button type="button" className="btn" onClick={() => { setFailure(null); void reload(); }}>Reload</button> {codeButton}</div>
      </div>}
      {snapshot.notice && snapshot.notice !== dismissedNotice && <div role="alert" className="notice warn">
        <Icon name="warn" />
        <div>{snapshot.notice} <button type="button" className="btn" onClick={() => setDismissedNotice(snapshot.notice)}>Dismiss</button></div>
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
          <button type="button" className="btn" onClick={() => { remember(UPGRADE_DISMISSED_KEY, "true"); setUpgradeDismissed(true); }}>Dismiss</button>
        </div>
      </div>}
      <div className="ws-announcement" role="status">{announcement}</div>
      {removed && <div className="notice info" role="status">
        <Icon name="info" />
        <div>Removed {removed.row.name}.{removed.target ? ` Its windows moved to ${removed.target}, and stay there if you undo.` : ""}{" "}
          <button type="button" className="btn" disabled={saving} onClick={() => restore(removed)}>Undo</button>{" "}
          <button type="button" className="btn" onClick={() => setRemoved(null)}>Dismiss</button>
        </div>
      </div>}
      {moved && <div className="notice info" role="status">
        <Icon name="info" />
        <div>Moved {moved.name} to {moved.to}.{" "}
          <button type="button" className="btn" disabled={saving} onClick={() => { void save({ kind: "display", name: moved.name, display: moved.from }); setMoved(null); }}>Undo</button>{" "}
          <button type="button" className="btn" onClick={() => setMoved(null)}>Dismiss</button>
        </div>
      </div>}
      {platform === "linux" && host.bar?.unavailable && <p className="sub" role="note">{host.bar.unavailable}</p>}
      <PanelRow panel="workspaces" first={compact ? rail(true) : drawList} folded={rail(false)} compact={compact} second={<div className={`ws-centre${compact && detail ? " sheet" : ""}`}><PanelRow panel="pane" compact={compact} first={
        <DesktopMap status={snapshot.status} rows={rows} tiling={tiling} platform={platform} bar={barShown} selection={asMapSelection(selection)}
          barOn={barOn} paused={!!snapshot.status.paused} onSelect={select} away={away} hiddenReadings={hidden}
          onAction={selectInInspector}
          onCreate={saving || snapshot.problem ? undefined : (prefill) => openDialog({ kind: "create", ...prefill })}
          onMove={saving || snapshot.problem ? undefined : (name, display) => {
            const row = rows.find((candidate) => candidate.name === name);
            const target = snapshot.status.displays.find((screen) => screen.id === display);
            if (!row || !target) return;
            setMoved({ name, from: row.display, to: target.name });
            void save({ kind: "display", name, display: displayPreference(target, snapshot.status.displays) });
          }} />
      } second={
        <article ref={inspector} className="ws-inspector" tabIndex={-1} aria-label="Selection settings" hidden={compact && !detail}
          onKeyDown={(event) => { if (compact && event.key === "Escape") back(); }}>
          <div className="ws-inspector-content">
            {compact && detail && <button ref={backButton} type="button" className="btn" onClick={back}><Icon name="back" /> Back to the map</button>}
            {((!selection && !rows.length) || (selection && "map" in selection && selection.map.kind === "guide")) && guiding ? <Guide steps={steps}
              onOpen={select} onCreate={() => openDialog({ kind: "create" })} canCreate={!saving && !snapshot.problem}
              footer={<div className="ws-card"><p>Changes save to your configuration.</p>{codeButton}</div>}
              onHide={() => { setGuideHidden(true); setHideGuide(true); setSelection(null); }} />
              : paneMap ? <MapPane selection={paneMap} status={snapshot.status} rows={rows} tiling={tiling}
              macos={barShown} saveStatus={saveStatus} onSelect={selectInInspector} onCreate={(prefill) => openDialog({ kind: "create", ...prefill })}
              barOn={barOn} onBarChanged={() => setBarRevision((n) => n + 1)}
              saveTiling={snapshot.problem ? undefined : (update) => void saveSettings(update)}
              openZones={(display, startOnDisplay) => setZoneEditor({ level: { workspace: null, display }, startOnDisplay })} wayland={wayland}
              away={away} onForget={snapshot.problem || saving ? undefined : forgetDisplay} />
              : selection && "setup" in selection ? setupPage(selection.setup) : rows[selected] ? (
              <WorkspaceInspector key={rows[selected].name} row={rows[selected]} index={selected} total={rows.length} status={snapshot.status}
                benches={snapshot.benches} saveStatus={saveStatus}
                editBlockedReason={saving ? "Wait for the current change to finish." : snapshot.problem ? "Fix the configuration before switching." : undefined}
                edit={(edit) => void save(edit)}
                rename={() => openDialog({ kind: "rename", row: rows[selected] })}
                remove={() => openDialog({ kind: "remove", row: rows[selected] })}
                switchTo={() => void manage({ switch: rows[selected].name })}
                openZones={(scope) => {
                  const row = rows[selected];
                  const shown = displayState(row, snapshot.status).display?.id;
                  setZoneEditor({ level: { workspace: row.name, display: scope === "display" && shown && row.displayLayouts?.[shown] ? shown : null }, shown });
                }}
                zoneResolution={resolveZones({ workspace: rows[selected].name, display: displayState(rows[selected], snapshot.status).display?.id ?? null }, tiling, rows, allDisplays(snapshot.status.displays, snapshot.status.knownDisplays))}
                displayLayout={displayLayout(tiling, displayState(rows[selected], snapshot.status).display, allDisplays(snapshot.status.displays, snapshot.status.knownDisplays)).layout}
                keyDigit={platform === "macos" || snapshot.status.capabilities?.automation ? {
                  value: switchDigit(tiling, rows[selected].name),
                  free: freeDigits(tiling, snapshot.leaderKeys, platform, rows[selected].name),
                  onChange: (digit) => {
                    const name = rows[selected].name;
                    void saveSettings((settings) => (digit ? bindDigit(settings, name, digit) : unbindDigit(settings, name)));
                  },
                } : undefined} />
            ) : <>
              <h2>Set up your Workspaces</h2>
              <p>A Workspace groups windows on one display. Give each Workspace a name, colour and preferred display.</p>
              <button type="button" className="btn ink" disabled={saving || !!snapshot.problem} onClick={() => openDialog({ kind: "create" })}>New Workspace</button>
              <div className="ws-card"><p>Changes save to your configuration.</p>{codeButton}</div>
            </>}
          </div>
        </article>
      } /></div>} />
      {zoneEditor && <ZoneEditor target={zoneEditor} snapshot={snapshot} onApply={applyZones} onClose={() => setZoneEditor(null)} />}
      {dialogue && <WorkspaceDialog dialogue={dialogue.value} snapshot={dialogue.base} saving={saving} error={failure?.message ?? null}
        onSave={(edit) => void save(edit)} onKeys={(name, digit) => void saveSettings((settings) => bindDigit(settings, name, digit))} onClose={() => { setDialogue(null); setFailure(null); }}
        onReload={() => { setDialogue(null); setFailure(null); void reload(); }} onRecover={() => void manage("recover")} />}
    </div>
  );
}
