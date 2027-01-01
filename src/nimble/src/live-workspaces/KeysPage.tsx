import { useContext, useEffect, useRef, useState } from "react";
import Dialog from "../app/Dialog";
import { Segmented } from "../app/controls";
import { OpenSetupContext } from "../app/openSetup";
import { Icon } from "../app/icons";
import { readyToRecord } from "../app/keyLayout";
import { keyLabel } from "../app/keys";
import { useHost, waylandKeys } from "../app/platform";
import { useToast } from "../app/toast";
import { mainLeader, startTiling, stopTiling, turnOnHyper } from "../onboarding/setup";
import { setupDismissed, tilesLater } from "../onboarding/dismissed";
import { hyperKeyCap } from "../leader/hyperOptions";
import LeaderCaps from "../leader/LeaderCaps";
import { useHeldKeys } from "../leader/useHeldKeys";
import { useLeaders } from "../leader/useLeaders";
import { useNeeds } from "../onboarding/useNeeds";
import PermissionsDialog from "../onboarding/PermissionsDialog";
import { recordedKey, unusableKey } from "../leader/triggers";
import { liveWorkspaces, type WorkspaceLayout } from "./api";
import type { Platform } from "../runtime/types";
import {
  applyPlan, assess, bind, chordId, chordsFor, clearAll, DEFAULT_CYCLE_LAYOUT, DEFAULT_TOGGLE_NIMBLE, defaultCycleActive, defaultToggleActive, digitsOutOfOrder, offered, refusedChords, renumber, shortChord, workspaceKeyCount,
  setToggle, setWrap, suggestions, toggleState, unbind, windowHint, PANEL_COMMANDS, WINDOW_NAMES, workspaceLayer, wrapState, type KeyCell, type Planned, type WindowCommand, WINDOW_COMMANDS,
} from "./keyBindings";
import ChangeStyle, { type StyleChange } from "./ChangeStyle";
import { Chord, SummaryRows } from "./KeyCaps";
import { applyStyle, boundNow, currentStyle, HYPER, planStyle, styleSummary, summaryRows, takesBarKeys, type StyleContext } from "./keyStyles";
import { focusOn, plural, TITLE_ID } from "./page";
import { Card, PageHead, RowSplit } from "./PageParts";
import { plateStyle } from "./presentation";
import ResetKeys from "./ResetKeysDialog";
import { resetKeys, undoShortcuts, type ShortcutChange } from "./resetKeys";
import type { SetupProps } from "./SetupControls";
import type { TilingSettings } from "./tiling";
import { useStyleContext } from "./useStyleContext";

function cellId(cell: KeyCell): string {
  if (cell.kind === "window") return `window:${cell.command}`;
  return "workspace" in cell ? `${cell.kind}:${cell.workspace}` : cell.kind;
}

const DIRECTIONS = ["left", "down", "up", "right"] as const;
const DIRECTION_NAMES = { left: "Left", down: "Down", up: "Up", right: "Right" } as const;
const GRID_VERBS = [["focus", "Focus", "Move focus to the neighbouring window"], ["move", "Move", "Swap with the neighbouring window or move into an empty zone"], ["join", "Join", "Group the window with its neighbour"]] as const;
const SINGLE_COMMANDS: WindowCommand[] = ["previous", "next", "resize shrink", "resize grow", "balance", "toggle-layout", "cycle-layout", "choose-layout", "toggle-float", "toggle-fullscreen", "flatten", "close-window", "close-others", "undo", "redo", "bar-focus", "toggle-display-awake", "toggle-pointer-focus", "toggle-nimble", "show-keys", "rule-from-window", "service"];
const MORE_COMMANDS: { title: string; commands: WindowCommand[]; snap?: boolean }[] = [
  { title: "Bar panels", commands: [...PANEL_COMMANDS] },
  { title: "Displays", commands: ["focus-display next", "focus-display previous", "focus-display left", "focus-display right", "focus-display up", "focus-display down", "send-to-display next", "send-to-display previous", "send-to-display left", "send-to-display right", "send-to-display up", "send-to-display down", ...WINDOW_COMMANDS.filter((command) => command.startsWith("workspace-"))] },
  { title: "Layouts", commands: ["layout tiles", "layout split", "layout main-and-stack", "layout accordion", "layout scrolling", "layout zones", "layout float", "rotate-split", "make-main", "more-in-main", "fewer-in-main"] },
  { title: "Scrolling columns", commands: ["column take-in", "column take-out", "column cycle-width", "column maximise", "column centre"] },
  { title: "Snap", snap: true, commands: WINDOW_COMMANDS.filter((command) => command.startsWith("snap ")) },
];

function cellName(cell: KeyCell): string {
  switch (cell.kind) {
    case "window": return WINDOW_NAMES[cell.command];
    case "switch": return `Switch to ${cell.workspace}`;
    case "send": return `Send window to ${cell.workspace} and follow`;
    case "bring": return `Bring ${cell.workspace} to the focused display`;
    case "previous": return "Previous Workspace";
    case "next": return "Next Workspace";
    case "back": return "Back to the last Workspace";
    case "sendPrevious": return "Send window to the previous Workspace and follow";
    case "sendNext": return "Send window to the next Workspace and follow";
  }
}

const HELD = [["ctrlKey", "Control"], ["altKey", "Alt"], ["shiftKey", "Shift"], ["metaKey", "Super"]] as const;

function ChordButton({ cell, chords, builtIn, platform, recording, refused, disabled, stillHeld, onStart, onStop, onKeep, onRecord, onUnusable, onClear }: {
  cell: KeyCell;
  chords: string[];
  builtIn: boolean;
  platform: Platform;
  recording: boolean;
  refused: boolean;
  disabled: boolean;
  stillHeld: (event: KeyboardEvent) => boolean;
  onStart: () => void;
  onStop: () => void;
  onKeep: () => void;
  onRecord: (chord: string) => void;
  onUnusable: (text: string) => void;
  onClear: () => void;
}) {
  const [held, setHeld] = useState("");
  const button = useRef<HTMLButtonElement>(null);
  const handlers = useRef({ onStop, onKeep, onRecord, onUnusable, onClear });
  useEffect(() => {
    handlers.current = { onStop, onKeep, onRecord, onUnusable, onClear };
  });
  useEffect(() => {
    if (!recording) return;
    const listen = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      if (stillHeld(event)) return;
      const { onStop, onKeep, onRecord, onUnusable, onClear } = handlers.current;
      if (event.key === "Escape") return onStop();
      const modifiers = HELD.filter(([flag]) => event[flag]).map(([, name]) => name);
      if ((event.key === "Backspace" || event.key === "Delete") && !modifiers.length) {
        onClear();
        return onStop();
      }
      const chord = recordedKey(event, "shortcut", platform);
      const unusable = unusableKey(event, platform);
      if (unusable) return onUnusable(unusable);
      if (!chord) {
        setHeld(modifiers.length ? keyLabel(`${modifiers.join("+")}+…`, platform) : "");
        onKeep();
        return;
      }
      onRecord(shortChord(chord));
    };
    const away = (event: PointerEvent) => {
      if (!button.current?.contains(event.target as Node)) handlers.current.onStop();
    };
    window.addEventListener("keydown", listen, true);
    window.addEventListener("pointerdown", away, true);
    return () => {
      window.removeEventListener("keydown", listen, true);
      window.removeEventListener("pointerdown", away, true);
    };
  }, [recording, platform, stillHeld]);
  const label = chords.length ? keyLabel(chords[0], platform) : "No key";
  return (
    <span className="ws-chord">
      <button ref={button} type="button" disabled={disabled} data-cell={cellId(cell)}
        className={`kc sm${recording ? " listening" : ""}${chords.length ? "" : " empty"}${refused ? " bad" : ""}`}
        aria-label={recording ? `${cellName(cell)}: listening. Press keys, Esc cancels, ${platform === "macos" ? "Delete" : "Backspace"} clears.` : `${cellName(cell)}: ${label}. Press to record a new key.`}
        onClick={(event) => {
          setHeld("");
          event.currentTarget.focus();
          if (recording) onStop();
          else onStart();
        }}
        onKeyDown={(event) => {
          if (!recording && (event.key === "Backspace" || event.key === "Delete") && chords.length) {
            event.preventDefault();
            onClear();
          }
        }}>
        {recording ? held || "Press keys…" : chords.length ? label : "—"}
      </button>
      {builtIn && <small className="ws-muted">Built in</small>}
      {chords.length > 1 && <small className="ws-muted">also {chords.slice(1).map((chord) => keyLabel(chord, platform)).join(", ")}</small>}
      {refused && <small className="ws-warn"><Icon name="warn" /> Another app holds this key</small>}
    </span>
  );
}

function PlanTable({ title, plan, platform }: { title: string; plan: Planned[]; platform: Platform }) {
  if (!plan.length) return null;
  return (
    <section className="ws-plan" aria-label={title}>
      <h3>{title}</h3>
      <table>
        <tbody>{plan.map((step) => (
          <tr key={cellId(step.cell)} className={step.skipped ? "skipped" : undefined}>
            <th scope="row">{cellName(step.cell)}</th>
            <td><kbd className="kc xs">{keyLabel(step.chord, platform)}</kbd></td>
            <td>{step.skipped && <small className="ws-muted">Skipped. {step.skipped}</small>}</td>
          </tr>
        ))}</tbody>
      </table>
    </section>
  );
}

const RECORD_FOR_MS = 14_000;
const OWN_SHOWN = 8;
const LAYOUT_NAMES: Record<WorkspaceLayout, string> = { tiles: "Tiles", split: "Split", "main-and-stack": "Main and stack", accordion: "Accordion", scrolling: "Scrolling", zones: "Zones", float: "Float" };

export default function KeysPage({ snapshot, disabled, save, saveError, saveStatus }: SetupProps) {
  const host = useHost();
  const { platform } = host;
  const stillHeld = useHeldKeys(platform);
  const tiling = snapshot.tiling;
  const names = snapshot.workspaces.map((row) => row.name);
  const [recording, setRecording] = useState<string | null>(null);
  const [notice, setNotice] = useState<{ cell: string; text: string } | null>(null);
  const [clash, setClash] = useState<{ cell: KeyCell; chord: string; does: string } | null>(null);
  const [plan, setPlan] = useState<{ scope: "all" | "window"; steps: Planned[] } | null>(null);
  const [clearing, setClearing] = useState(false);
  const clearButton = useRef<HTMLButtonElement>(null);
  const [skipped, setSkipped] = useState<Planned[]>([]);
  const toast = useToast();
  const openSetup = useContext(OpenSetupContext);
  const [changing, setChanging] = useState(false);
  const [styleRefused, setStyleRefused] = useState(false);
  const [resetting, setResetting] = useState(false);
  const [resetRefused, setResetRefused] = useState(false);
  const [applying, setApplying] = useState(false);
  const [reviewing, setReviewing] = useState(false);
  const { config, status: leaderStatus } = useLeaders();
  const hyperKey = leaderStatus?.hyper?.key ? hyperKeyCap(leaderStatus.hyper.key) : undefined;
  const styleContext = useStyleContext(snapshot, hyperKey);
  const { layout, labels } = styleContext;
  const barTakesKeys = takesBarKeys(styleContext);
  const style = currentStyle(tiling, styleContext);
  const managing = !!snapshot.status.enabled || snapshot.status.ownership === "manager";
  const { needs, check } = useNeeds(style && { ...style, tile: managing || style.style !== "snap", trigger: null }, !!style && !disabled);
  const main = mainLeader(config);
  const nowBound = boundNow(tiling, style, styleContext);
  const own = style ? nowBound.filter((key) => key.own) : [];
  const blank = !nowBound.length && !config?.leaders.some((leader) => leader.trigger.key || leader.items.length);
  const off = needs.some(({ state }) => state !== "allowed" && state !== "waiting");
  const applyStyleChange = async ({ choice, given, current }: StyleChange) => {
    const change: ShortcutChange = { before: tiling, after: tiling };
    const wasManaging = managing || tilesLater();
    let restoreHyper: (() => Promise<void>) | null = null;
    const fill = (settings: TilingSettings | null, leaderKeys: StyleContext["leaderKeys"]) => {
      const now = { ...styleContext, leaderKeys };
      const next = applyStyle(settings, planStyle(choice, now, settings, current, given));
      if (choice.style === "scrolling") return { ...next, layout: "scrolling" as const };
      return choice.style !== "snap" && next.layout === "scrolling" ? { ...next, layout: "tiles" as const } : next;
    };
    setApplying(true);
    const done = await save((settings, latest) => {
      Object.assign(change, { before: settings, after: fill(settings, latest.leaderKeys) });
      return change.after ?? settings;
    }, { checkLeaderRevision: true });
    setStyleRefused(!done);
    if (!done) return setApplying(false);
    try {
      if (choice.modifier === HYPER) restoreHyper = await turnOnHyper();
      if (choice.style === "snap") await stopTiling(managing);
      else if (!managing) await startTiling();
    } catch (error) {
      toast(String(error).replace(/^Error: /, ""), "warn");
    }
    setApplying(false);
    setChanging(false);
    toast("Key style saved.", "ok", { label: "Undo", run: () => {
      void save((settings) => ({
        ...undoShortcuts(settings, change), layout: settings.layout === change.after?.layout ? change.before?.layout : settings.layout,
      }), { undo: true }).then(async (undone) => {
        if (!undone) return;
        await restoreHyper?.();
        if (wasManaging && choice.style === "snap") await startTiling();
        if (!wasManaging && choice.style !== "snap") await stopTiling(true);
        toast("Key style put back.");
      }).catch((error: unknown) => toast(String(error).replace(/^Error: /, ""), "warn"));
    } });
  };
  const reset = async () => {
    const change: ShortcutChange = { before: tiling, after: tiling };
    setApplying(true);
    const done = await save((settings, latest) => {
      Object.assign(change, { before: settings, after: resetKeys(settings, { ...styleContext, leaderKeys: latest.leaderKeys }).settings });
      return change.after ?? settings;
    }, { checkLeaderRevision: true });
    setApplying(false);
    setResetRefused(!done);
    if (!done) return;
    setResetting(false);
    toast("Keys reset.", "ok", { label: "Undo", run: () => {
      void save((settings) => undoShortcuts(settings, change), { undo: true }).then((undone) => { if (undone) toast("Your keys are back."); });
    } });
  };
  const wrap = wrapState(tiling);
  const again = toggleState(tiling);
  const againDisabled = again === null ? "Set a Switch to it key first"
    : disabled ? "Fix the configuration first" : undefined;
  const [stopPreference, setStopPreference] = useState(true);
  const stop = wrap === null || wrap === "mixed" ? stopPreference : wrap === "stop";
  const wrapDisabled = wrap === null ? "Set a Previous or Next key first"
    : disabled ? "Fix the configuration first" : undefined;
  const refused = refusedChords(snapshot.status.shortcutError);
  const works = platform === "macos" || !!snapshot.status.capabilities?.automation;

  const [armed, setArmed] = useState(0);
  const holding = useRef(false);
  const holdKeys = (recording: boolean) => {
    holding.current = recording;
    void liveWorkspaces({ kind: "recordKeys", recording }).catch(() => {});
  };
  useEffect(() => {
    if (!recording) return;
    const timer = window.setTimeout(() => {
      setRecording(null);
      setNotice({ cell: recording, text: "Stopped listening. Choose the key again to record one." });
      holding.current = false;
      void liveWorkspaces({ kind: "recordKeys", recording: false }).catch(() => {});
    }, RECORD_FOR_MS);
    return () => window.clearTimeout(timer);
  }, [recording, armed]);
  useEffect(() => () => {
    if (holding.current) void liveWorkspaces({ kind: "recordKeys", recording: false }).catch(() => {});
  }, []);

  const apply = async (update: (current: TilingSettings) => TilingSettings, cell?: string) => {
    if (await save(update) && cell) setNotice(null);
  };
  const record = (cell: KeyCell, chord: string) => {
    setRecording(null);
    holdKeys(false);
    const verdict = assess(tiling, cell, chord, snapshot.leaderKeys, platform);
    if (verdict.kind === "refused") return setNotice({ cell: cellId(cell), text: verdict.message });
    if (verdict.kind === "same") return;
    if (verdict.kind === "clash") return setClash({ cell, chord: verdict.chord, does: verdict.does });
    setClash(null);
    void apply((current) => bind(current, cell, chord, stop), cellId(cell));
  };
  const cellProps = (cell: KeyCell) => {
    const id = cellId(cell);
    const saved = chordsFor(tiling, cell);
    const builtIn = cell.kind === "window" && cell.command === "toggle-nimble" && defaultToggleActive(tiling, platform)
      ? DEFAULT_TOGGLE_NIMBLE
      : cell.kind === "window" && cell.command === "cycle-layout" && defaultCycleActive(tiling, platform)
        ? DEFAULT_CYCLE_LAYOUT
        : null;
    const chords = builtIn ? [builtIn] : saved;
    return {
      cell, chords, platform, disabled, stillHeld, builtIn: !!builtIn,
      recording: recording === id,
      refused: chords.some((chord) => refused.includes(chordId(chord))),
      onStart: () => {
        setNotice(null);
        setClash(null);
        setRecording(id);
        void readyToRecord(platform);
        holdKeys(true);
      },
      onStop: () => {
        setRecording((current) => (current === id ? null : current));
        holdKeys(false);
      },
      onKeep: () => {
        setArmed((count) => count + 1);
        holdKeys(true);
      },
      onRecord: (chord: string) => record(cell, chord),
      onUnusable: (text: string) => {
        setRecording(null);
        holdKeys(false);
        setNotice({ cell: id, text });
      },
      onClear: () => { if (saved.length) void apply((current) => unbind(current, cell), id); },
    };
  };
  const focusCell = (id: string) => [...document.querySelectorAll<HTMLButtonElement>("button[data-cell]")]
    .find((button) => button.dataset.cell === id)?.focus();
  const inline = (cell: KeyCell) => {
    const id = cellId(cell);
    if (clash && cellId(clash.cell) === id) {
      const old = chordsFor(tiling, cell)[0];
      return (
        <div className="ws-clash" role="alert">
          <p>{keyLabel(clash.chord, platform)} already {clash.does}.</p>
          <button type="button" className="btn" disabled={disabled} onClick={() => {
            setClash(null);
            focusCell(id);
            void apply((current) => bind(current, cell, clash.chord, stop), id);
          }}>Use it here</button>
          <button type="button" className="btn ghost" onClick={() => { setClash(null); focusCell(id); }}>{old ? `Keep ${keyLabel(old, platform)}` : "Cancel"}</button>
        </div>
      );
    }
    if (notice?.cell === id) return <p className="ws-clash" role="alert"><Icon name="lock" /> {notice.text}</p>;
    return null;
  };
  const bound = workspaceKeyCount(tiling, names);
  const suggest = (scope: "all" | "window") => {
    setClearing(false);
    setSkipped([]);
    const windows = suggestions(tiling, names, snapshot.leaderKeys, platform, "window", labels, barTakesKeys);
    setPlan({ scope, steps: scope === "window" ? windows : [
      ...suggestions(tiling, names, snapshot.leaderKeys, platform, "workspace", labels), ...windows,
    ] });
  };
  const adding = plan?.steps.filter((step) => !step.skipped).length ?? 0;
  const windowCell = (command: WindowCommand): KeyCell => ({ kind: "window", command });
  const lastName = names[names.length - 1];
  const nextKey = chordsFor(tiling, { kind: "next" })[0];

  return (
    <div className="wp-page wp-keys">
      <PageHead title="Keys" scope="Everywhere" saveStatus={saveStatus}
        sub={blank ? setupDismissed() ? "You skipped setup. Nothing changed." : "Choose a key style to get started."
          : style ? `${styleSummary(style, platform)} · ${managing ? `${LAYOUT_NAMES[tiling?.layout ?? "tiles"]} layout` : "Tiling off"}` : "Your own keys."}
        tools={<>
          <button type="button" className={blank ? "btn" : "btn ink"} disabled={disabled} onClick={() => { setStyleRefused(false); setChanging(true); }}>Change key style…</button>
          {blank && <button type="button" className="btn ink" onClick={() => openSetup("quick")}>Turn on with Quick start</button>}
        </>} />
      {blank ? <>
        <p className="notice info" role="note"><span>No keys yet. Add keys in Workspaces or Leader Cuts.</span></p>
        <div className="key-summary-end"><button type="button" className="btn ghost" onClick={() => openSetup()}>Set up Nimble…</button></div>
      </> : <section className="key-summary" aria-label="Your main keys">
        {managing && names.length > 0 && <ul className="key-chips" aria-label="Workspaces">{names.map((name, index) => <li key={name} className="pill">{labels[index]} · {name}</li>)}</ul>}
        <div className="ob-summary">
          {main?.trigger.key && <div className="key-row"><span>Open the {main.name} menu</span><LeaderCaps trigger={main.trigger} platform={platform} size="sm" /></div>}
          <SummaryRows rows={summaryRows(style, nowBound, styleContext)} />
          {own.slice(0, OWN_SHOWN).map((key) => <div key={`${key.group} ${key.chord}`} className="key-row"><span>{key.label}<span className="pill">Yours</span></span><Chord chord={key.chord} command={key.command} platform={platform} layout={layout} modifier={style?.modifier} size="sm" /></div>)}
          {own.length > OWN_SHOWN && <small>{own.length - OWN_SHOWN} more of your keys are in My keys.</small>}
        </div>
      </section>}
      {off && <p className="notice warn" role="note"><Icon name="warn" /><span>Some keys aren’t working yet. They need your permission.</span><button type="button" className="btn sm" onClick={() => setReviewing(true)}>Review</button></p>}
      {reviewing && <PermissionsDialog needs={needs} onCheck={check} onClose={() => setReviewing(false)} />}
      {changing && <ChangeStyle snapshot={snapshot} context={styleContext} current={style} tiling={managing} movable={snapshot.status.ownership !== "unsupported"} busy={applying || !!disabled} error={applying || !styleRefused ? null : saveError}
        onApply={(change) => void applyStyleChange(change)} onClose={() => setChanging(false)} />}
      {resetting && <ResetKeys settings={tiling} context={styleContext} busy={applying || !!disabled} error={applying || !resetRefused ? null : saveError}
        onReset={() => void reset()} onClose={() => setResetting(false)} />}
      {snapshot.status.paused && <p className="notice warn" role="note"><Icon name="warn" /><span>Paused: these keys wait until you resume.</span></p>}
      {works && waylandKeys(host) && <p className="notice info" role="note"><Icon name="info" /><span>On Wayland, your desktop asks before Nimble can use these keys. If it has no shortcuts portal, such as Sway, bind a command like <code>nimble workspace-switch code</code> in its keyboard settings instead.</span></p>}
      {works && !workspaceLayer(tiling).enabled && <p className="notice info" role="note"><Icon name="info" /><span>The Workspace shortcut layer is off. Turn it back on in Leader Cuts → Workspace shortcuts.</span></p>}
      {snapshot.status.shortcutError && <p className="notice warn" role="alert"><Icon name="warn" /><span>{snapshot.status.shortcutError}</span></p>}
      {snapshot.status.serviceKeyError && <p className="notice warn" role="alert"><Icon name="warn" /><span>Your service keys are off until this is fixed. {snapshot.status.serviceKeyError}</span></p>}
      {plan && <Dialog title={plan.scope === "window" ? "Suggested window keys" : "Suggested keys"} className="ws-plan-dialog" onClose={() => setPlan(null)}
        footer={<>
          <button type="button" className="btn ghost" onClick={() => setPlan(null)}>Cancel</button>
          {adding > 0 && <button type="button" className="btn ink" disabled={disabled} data-autofocus
            onClick={() => {
              void save((current, latest) => applyPlan(current, plan.steps, stop, latest.leaderKeys, platform), { checkLeaderRevision: true });
              setPlan(null);
            }}>Add {adding} {adding === 1 ? "key" : "keys"}</button>}
        </>}>
        <div className="dlg-body">
          <p>{adding > 0 ? "Fills the keys you haven’t set. Keys you’ve set stay as they are." : "There’s nothing to add: every suggested key is set or taken."}</p>
          <PlanTable title="Workspaces" platform={platform} plan={plan.steps.filter((step) => step.cell.kind !== "window")} />
          <PlanTable title="Windows" platform={platform} plan={plan.steps.filter((step) => step.cell.kind === "window")} />
        </div>
      </Dialog>}
      {clearing && <section className="confirm" role="alert">
        <p>Remove {bound === 1 ? "1 Workspace key" : `all ${bound} Workspace keys`}? Window keys stay.</p>
        <button type="button" className="btn danger" disabled={disabled} onClick={() => {
          setClearing(false);
          focusOn(TITLE_ID);
          void apply((current) => clearAll(current, names));
        }}>Clear {plural(bound, "key")}</button>
        <button type="button" className="btn ghost" autoFocus onClick={() => { setClearing(false); clearButton.current?.focus(); }}>Keep</button>
      </section>}
      {skipped.length > 0 && <section className="notice info" role="status">
        <Icon name="info" />
        <div>Some digit keys stayed as they were:
          <ul className="ws-links">{skipped.map((step) => <li key={`${cellId(step.cell)} ${step.chord}`}>{cellName(step.cell)} · {keyLabel(step.chord, platform)} · {step.skipped}</li>)}</ul>
        </div>
      </section>}
      <section className="key-editor" aria-labelledby="key-editor-title">
        <div className="ob-pair">
          <div><h2 id="key-editor-title">Edit keys</h2>
            <p className="ws-muted">{works ? "These work anywhere while Nimble manages windows." : "Saved here and used where Nimble manages windows."} Choose a key, then press the keys you want. Esc cancels; {platform === "macos" ? "Delete" : "Backspace"} clears.</p></div>
          <div className="wp-head-tools">
            {digitsOutOfOrder(tiling, names, platform, labels, snapshot.leaderKeys) && <button type="button" className="btn" disabled={disabled} onClick={() => {
              setSkipped(renumber(tiling, names, platform, labels, snapshot.leaderKeys).skipped);
              focusOn(TITLE_ID);
              void apply((current) => renumber(current, names, platform, labels, snapshot.leaderKeys).settings);
            }}>Match digit keys to the order</button>}
            <button type="button" className="btn" disabled={disabled} onClick={() => suggest("all")}>Use the suggested keys…</button>
            <button ref={clearButton} type="button" className="btn ghost" disabled={disabled || !bound} onClick={() => { setPlan(null); setClearing(true); }}>Clear Workspace keys…</button>
            <button type="button" className="btn ghost" disabled={disabled} onClick={() => { setPlan(null); setClearing(false); setResetRefused(false); setResetting(true); }}>Reset keys…</button>
          </div>
        </div>
      <div className="wp-keys-grid">
        <div className="wp-col">
          <Card id="ws-workspace-keys" title="Workspaces">
            {names.length ? <div className="ws-key-table"><table>
              <thead><tr><th scope="col">Workspace</th><th scope="col">Switch to it</th><th scope="col">Send window and follow</th><th scope="col">Bring here</th></tr></thead>
              <tbody>{snapshot.workspaces.map((row, index) => {
                const switchCell: KeyCell = { kind: "switch", workspace: row.name };
                const sendCell: KeyCell = { kind: "send", workspace: row.name };
                const bringCell: KeyCell = { kind: "bring", workspace: row.name };
                return (
                  <tr key={row.name}>
                    <th scope="row"><span className="wp-named"><span className="ws-plate small" style={plateStyle(row.color, index)} aria-hidden="true">{labels[index]}</span><span title={row.name}>{row.name}</span></span></th>
                    <td><ChordButton {...cellProps(switchCell)} />{inline(switchCell)}</td>
                    <td><ChordButton {...cellProps(sendCell)} />{inline(sendCell)}</td>
                    <td><ChordButton {...cellProps(bringCell)} />{inline(bringCell)}</td>
                  </tr>
                );
              })}</tbody>
            </table></div> : <p className="ws-muted">Add a Workspace to give it keys.</p>}
            <RowSplit title="Same key again" hint={again === null ? againDisabled : again === "back"
              ? "Go back · pressing the key of the Workspace you're on goes back to the last one"
              : "Stay · pressing the key of the Workspace you're on keeps you there"}>
              <Segmented<"stay" | "back"> label="Same key again" size="sm" value={again === "back" ? "back" : "stay"}
                onChange={(value) => void apply((current) => setToggle(current, value === "back"))}
                options={[
                  { value: "stay", label: "Stay", disabled: againDisabled },
                  { value: "back", label: "Go back", disabled: againDisabled },
                ]} />
            </RowSplit>
            {again === "mixed" && <small className="ws-warn"><Icon name="warn" /> Some Workspace keys go back and some stay. Choose one for all.</small>}
          </Card>
          <Card id="ws-step" title="Step through Workspaces" note="In list order, on the focused display">
            <div className="ws-step-keys">
              {(["previous", "next", "back"] as const).map((kind) => (
                <div key={kind} className="ws-step">
                  <span>{kind === "previous" ? "Previous" : kind === "next" ? "Next" : "Back"}</span>
                  <ChordButton {...cellProps({ kind })} />
                  {kind === "back" && <small className="ws-muted">Last Workspace you were on</small>}
                  {inline({ kind })}
                </div>
              ))}
              {(["sendPrevious", "sendNext"] as const).map((kind) => (
                <div key={kind} className="ws-step">
                  <span>{kind === "sendPrevious" ? "Send to previous" : "Send to next"}</span>
                  <ChordButton {...cellProps({ kind })} />
                  <small className="ws-muted">Moves the window and follows it</small>
                  {inline({ kind })}
                </div>
              ))}
            </div>
            <RowSplit title="At the ends" hint={<>
              {wrap === null ? wrapDisabled : stop
                ? `Stop · ${nextKey ? keyLabel(nextKey, platform) : "Next"} on ${lastName ?? "the last Workspace"} does nothing`
                : `Wrap around · ${nextKey ? keyLabel(nextKey, platform) : "Next"} on ${lastName ?? "the last Workspace"} goes to ${names[0] ?? "the first"}`}
              {". Leader Cuts keep their own setting."}
            </>}>
              <Segmented<"stop" | "wrap"> label="At the ends" size="sm" value={stop ? "stop" : "wrap"}
                onChange={(value) => {
                  setStopPreference(value === "stop");
                  void apply((current) => setWrap(current, value === "stop"));
                }}
                options={[
                  { value: "stop", label: "Stop", disabled: wrapDisabled },
                  { value: "wrap", label: "Wrap around", disabled: wrapDisabled },
                ]} />
            </RowSplit>
            {wrap === "mixed" && <small className="ws-warn"><Icon name="warn" /> Previous and next keys differ. Choose one for both.</small>}
          </Card>
        </div>
        <Card id="ws-window-keys" title="Windows"
          tools={<button type="button" className="btn sm" disabled={disabled} onClick={() => suggest("window")}>Use the suggested window keys…</button>}>
          <div className="ws-key-table ws-direction-table">
            <table>
              <thead><tr><th scope="col"><span className="ws-hidden">Action</span></th>{DIRECTIONS.map((direction) => <th key={direction} scope="col">{DIRECTION_NAMES[direction]}</th>)}</tr></thead>
              <tbody>{GRID_VERBS.map(([verb, name, hint]) => (
                <tr key={verb}>
                  <th scope="row">{name}<small className="ws-muted">{hint}</small></th>
                  {DIRECTIONS.map((direction) => {
                    const cell = windowCell(`${verb} ${direction}`);
                    return <td key={direction}><ChordButton {...cellProps(cell)} />{inline(cell)}</td>;
                  })}
                </tr>
              ))}</tbody>
            </table>
          </div>
          <div className="wp-singles">
            {SINGLE_COMMANDS.filter((command) => offered(command, barTakesKeys) || chordsFor(tiling, windowCell(command)).length).map((command) => {
              const cell = windowCell(command);
              const hint = windowHint(command, platform);
              return (
                <div key={command} className="ws-step wp-single">
                  <span>{WINDOW_NAMES[command]}</span>
                  <ChordButton {...cellProps(cell)} />
                  {hint && <small className="ws-muted">{hint}</small>}
                  {inline(cell)}
                </div>
              );
            })}
          </div>
          {MORE_COMMANDS.filter(({ commands }) => commands.some((command) => offered(command, barTakesKeys) || chordsFor(tiling, windowCell(command)).length)).map(({ title, commands, snap }) => (
            <details key={title} className="key-more">
              <summary>{title}<small className="ws-muted">{plural(commands.filter((command) => chordsFor(tiling, windowCell(command)).length).length, "key")} set{snap ? " · works with management off" : ""}</small></summary>
              <div className="wp-singles">{commands.map((command) => {
                const cell = windowCell(command);
                const hint = windowHint(command, platform);
                return (
                  <div key={command} className="ws-step wp-single">
                    <span>{WINDOW_NAMES[command]}</span>
                    <ChordButton {...cellProps(cell)} />
                    {hint && <small className="ws-muted">{hint}</small>}
                    {inline(cell)}
                  </div>
                );
              })}</div>
            </details>
          ))}
        </Card>
      </div>
      </section>
    </div>
  );
}
