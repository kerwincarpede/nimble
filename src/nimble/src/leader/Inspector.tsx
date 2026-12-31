import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import Dropdown, { type DropdownOption } from "../app/Dropdown";
import FileText from "../app/FileText";
import { seconds } from "../app/format";
import { ConfirmBlock, InlineConfirm, NameField } from "../app/forms";
import { Fader, Segmented } from "../app/controls";
import { Icon } from "../app/icons";
import { readyToRecord } from "../app/keyLayout";
import { keyLabel } from "../app/keys";
import { useOpenSettings } from "../app/openSettings";
import { runsCompositorCommand, useHost, waylandKeys } from "../app/platform";
import { useToast } from "../app/toast";
import { runtime } from "../runtime/api";
import { TargetFields } from "../runtime/TargetFields";
import { usePageEvent } from "../runtime/usePageEvent";
import { blankTarget, type Permissions } from "../runtime/types";
import type { Profile } from "../workspace/api";
import { CAPS_LOCK_EVENT, leader as request } from "./api";
import { useInstalledApps } from "../workspace/apps";
import { sameAppIdentity } from "../workspace/layouts";
import { targetLabel } from "./targetLabel";
import { KINDS, KIND_ICONS, convertItem, followsTarget, kindOf, labelOf, namedItem, withSnippet, workspaceLabel, type Kind } from "./keymap";
import SnippetField from "./SnippetField";
import { isNamedKey, isReservedKey, keySpoken, keyText, menuKeyOf } from "./menuKeys";
import { isModifierKey, restorable } from "./navigation";
import { capsLockTapAvailable } from "./hyperOptions";
import { HINT_RANGE, HOLD_RANGE, conflicts, countItems, holdLabel, leaderError, modeHelp, nativeKeyHelp, nativeOnly, quickKeys, recordedKey, registeredCode, tapOrHold, triggerPhrase, triggerProblem, unusableKey } from "./triggers";
import type { HelpMode, Leader, LeaderStatus, MenuItem, TriggerMode } from "./types";
import { useAutosave } from "./useAutosave";
import { useHeldKeys } from "./useHeldKeys";

interface LeaderProps {
  leader: Leader;
  leaders: Leader[];
  status: LeaderStatus | null;
  saved: boolean;
  onChange: (leader: Leader) => void;
  onRemove?: () => void;
  autoFocus?: "name" | "key";
  confirmLabel?: string;
}

export function LeaderSettings({ leader, leaders, status, saved, onChange, onRemove, autoFocus, confirmLabel = "Done" }: LeaderProps) {
  const host = useHost();
  const { platform } = host;
  // With the keyboard helper running, Wayland captures keys like X11 does.
  const wayland = waylandKeys(host) && !status?.nativeInput;
  const openSettings = useOpenSettings();
  const toast = useToast();
  const [autosave] = useAutosave();
  const ids = useId();
  const [listening, setListening] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [permissions, setPermissions] = useState<Permissions | null>(null);
  const cap = useRef<HTMLButtonElement>(null);
  const stillHeld = useHeldKeys(platform);
  const trigger = leader.trigger;
  const clash = conflicts(leaders).has(leader.id);
  const problem = triggerProblem(trigger, platform, wayland, status?.hyper);
  const native = status?.nativeInput ?? false;
  const nativeWhy = status?.nativeError ?? (platform === "linux" && wayland ? "Wayland can't watch for a tapped or held key" : "Tap and Hold aren't available on this desktop");

  useEffect(() => {
    if (platform !== "macos") return;
    runtime({ kind: "permissions" }).then(setPermissions).catch(() => {});
  }, [platform]);

  useEffect(() => {
    if (!listening) return;
    cap.current?.focus();
    const timer = setTimeout(() => setListening(false), 15_000);
    return () => {
      clearTimeout(timer);
      void request({ kind: "recordTrigger", enabled: false }).catch(() => {});
    };
  }, [listening]);

  const start = () => {
    setMessage(null);
    Promise.all([request({ kind: "recordTrigger", enabled: true }), readyToRecord(platform)])
      .then(() => setListening(true))
      .catch((error: unknown) => setMessage(String(error)));
  };

  const record = (event: KeyboardEvent) => {
    if (!listening) return;
    event.preventDefault();
    event.stopPropagation();
    if (!stillHeld(event)) take(event);
  };
  const take = (event: Parameters<typeof recordedKey>[0]) => {
    if (event.code === "Escape") {
      setListening(false);
      setMessage(null);
      return;
    }
    const key = recordedKey(event, trigger.mode, platform);
    const problem = key && triggerProblem({ ...trigger, key }, platform, wayland, status?.hyper);
    if (!key || problem) {
      if (trigger.mode !== "shortcut" && (event.ctrlKey || event.altKey || event.metaKey || event.shiftKey) && !/^(Shift|Control|Alt|Meta)/.test(event.code)) {
        setMessage("Tap and Hold use one key on its own. Choose Shortcut for a combination.");
      } else if (trigger.mode === "shortcut") {
        if (/^(Shift|Control|Alt|Meta)/.test(event.code)) return;
        setMessage(unusableKey(event, platform) ?? problem ?? "Press the main key of the shortcut while holding any modifiers.");
      } else {
        setMessage(problem || nativeKeyHelp(platform));
      }
      return;
    }
    onChange({ ...leader, trigger: { ...trigger, key } });
    setMessage(null);
    setListening(false);
  };

  usePageEvent(CAPS_LOCK_EVENT, () => take({ code: "CapsLock", key: "CapsLock", keyCode: 20, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false }), listening);

  const error = leaderError(status, leader.id);
  const setMode = (mode: TriggerMode) => {
    const key = mode === "shortcut" && nativeOnly(trigger.key) ? "" : trigger.key;
    onChange({ ...leader, trigger: { ...trigger, mode, key } });
  };

  const note = !trigger.key
    ? "No key yet. Click the key to record one."
    : tapOrHold(trigger)
      ? `Tap or hold ${keyLabel(trigger.key, platform)} anywhere to open this menu.`
      : trigger.mode === "hold"
      ? `Hold ${keyLabel(trigger.key, platform)} for ${seconds(trigger.holdMs)} anywhere to open this menu.`
      : `${trigger.mode === "tap" ? "Tap" : "Press"} ${keyLabel(trigger.key, platform)} anywhere to open this menu.`;

  return (
    <>
      <NameField id={`${ids}-name`} label="Leader name" data-autofocus={autoFocus === "name" || undefined} value={leader.name} maxLength={30}
        problem={leader.name.trim() ? null : "Name this leader."} onChange={(e) => onChange({ ...leader, name: e.target.value })} />
      <div className="field">
        <label htmlFor={`${ids}-description`}>Description</label>
        <input
          id={`${ids}-description`}
          type="text"
          value={leader.description ?? ""}
          maxLength={120}
          placeholder="Optional note about what this leader is for"
          autoComplete="off"
          onChange={(e) => {
            const value = e.target.value;
            if (value) {
              onChange({ ...leader, description: value });
            } else {
              const { description: _removed, ...rest } = leader;
              void _removed;
              onChange(rest);
            }
          }}
        />
      </div>
      <div className="trig-key">
        <button
          ref={cap}
          type="button"
          data-autofocus={autoFocus === "key" || undefined}
          className={`kc xl${listening ? " listening" : ""}${clash || problem ? " bad" : ""}${trigger.key ? "" : " empty"}`}
          aria-label={listening ? "Listening. Press the key you want. Esc to stop." : `${leader.name} leader key: ${triggerPhrase(trigger, platform)}. Click, then press a key.`}
          onClick={() => !listening && start()}
          onKeyDown={record}
          onBlur={() => setListening(false)}
        >
          {listening ? "…" : trigger.key ? keyLabel(trigger.key, platform) : "—"}
        </button>
        <p className="trig-note" role="status">{listening ? "Press the key you want. Esc to stop." : note}</p>
      </div>
      {message && <p className="msg bad" role="alert"><FileText text={message} /></p>}
      {clash && <div className="chip-note warn"><Icon name="warn" /><span>Another leader also uses {keyLabel(trigger.key, platform)}. Change one of them.</span></div>}
      {problem && !clash && <div className="chip-note warn"><Icon name="warn" /><span>{problem}</span></div>}
      <div className="field">
        <span className="label">How it opens</span>
        <Segmented<TriggerMode>
          label="How it opens"
          full
          value={trigger.mode}
          onChange={setMode}
          options={[
            { value: "tap", label: "Tap", disabled: native ? undefined : nativeWhy },
            { value: "hold", label: holdLabel(trigger.key), disabled: native ? undefined : nativeWhy },
            { value: "shortcut", label: "Shortcut" },
          ]}
        />
      </div>
      <p className="mode-help">{modeHelp(trigger)}</p>
      {trigger.mode !== "shortcut" && native && (
        <div className="field">
          <span className="label">Or choose a key</span>
          <div className="row tight quick-keys" role="group" aria-label="Or choose a key">
            {quickKeys(
              platform,
              trigger.mode === "tap" && capsLockTapAvailable(status?.hyper),
            ).filter((key) => !triggerProblem({ ...trigger, key }, platform, wayland, status?.hyper)).map((key) => (
              <button key={key} type="button" className="btn sm" aria-pressed={trigger.key === key} onClick={() => {
                setMessage(null);
                onChange({ ...leader, trigger: { ...trigger, key } });
              }}>
                {keyLabel(key, platform)}
              </button>
            ))}
          </div>
        </div>
      )}
      {trigger.mode !== "shortcut" && trigger.key === "AltRight" && platform !== "macos" && (
        <div className="chip-note warn"><Icon name="warn" /><span>Assigning Right Alt here can take away AltGr on layouts that use it.</span></div>
      )}
      {trigger.mode === "hold" && (
        <div className="field">
          <span className="label">Hold for</span>
          <Fader label="Hold for" min={HOLD_RANGE.min} max={HOLD_RANGE.max} step={HOLD_RANGE.step} tick={100} major={500} value={Math.min(HOLD_RANGE.max, Math.max(HOLD_RANGE.min, trigger.holdMs))} onChange={(holdMs) => onChange({ ...leader, trigger: { ...trigger, holdMs } })} />
        </div>
      )}
      <div className="row">
        <button type="button" className="btn" onClick={start} disabled={listening}>{trigger.mode === "shortcut" ? "Change shortcut" : "Change key"}</button>
        <button type="button" className="btn ink" disabled={!saved || !trigger.key} title={saved ? undefined : autosave ? `Choose ${confirmLabel} to save this leader, then try it.` : "Save Leader Cuts to try this leader."} onClick={() => request({ kind: "open", leaderId: leader.id }).catch((e: unknown) => toast(String(e), "warn"))}>
          Try it
        </button>
      </div>
      {!saved && <p className="msg">{autosave ? `Choose ${confirmLabel} to save your changes, then try them.` : "Save Leader Cuts to try your changes."}</p>}
      {platform === "macos" && trigger.mode !== "shortcut" && permissions?.inputMonitoring === "needed" && (
        <div className="chip-note warn"><Icon name="warn" /><span>Tap and Hold need Input Monitoring. <button type="button" className="link-btn" onClick={() => openSettings("permissions")}>Allow it in Settings</button></span></div>
      )}
      {trigger.mode !== "shortcut" && !native && !(platform === "linux" && wayland) && (
        <div className="chip-note warn"><Icon name="warn" /><span>{nativeWhy.replace(/\.$/, "")}. Choose Shortcut to use this leader here.</span></div>
      )}
      {platform === "linux" && wayland && (
        <div className="chip-note"><Icon name="info" /><span>Tap and Hold need X11. Use a shortcut here; your desktop asks you to approve it the first time.</span></div>
      )}
      {platform === "linux" && wayland && status?.portal.state === "unavailable" && (
        <div className="chip-note warn"><Icon name="warn" /><span>Your desktop could not register the shortcuts. Add a desktop shortcut that runs <span className="mono">nimble --leader</span> to open your first leader.</span></div>
      )}
      {platform === "windows" && trigger.mode !== "shortcut" && (
        <div className="chip-note"><Icon name="info" /><span>Apps running as administrator may ignore keys Nimble passes back.</span></div>
      )}
      {error && <div className="chip-note warn" role="alert"><Icon name="warn" /><span>{error}</span></div>}
      <div className="field hints-field">
        <span className="label">Key hints in this menu</span>
        <Segmented<HelpMode>
          label="Key hints in this menu"
          full
          size="sm"
          value={leader.helpMode}
          onChange={(helpMode) => onChange({ ...leader, helpMode })}
          options={[
            { value: "delayed", label: "After a pause" },
            { value: "always", label: "Always" },
            { value: "never", label: "Never" },
          ]}
        />
      </div>
      {leader.helpMode === "delayed" && (
        <div className="field">
          <span className="label">Show after</span>
          <Fader label="Show after" min={HINT_RANGE.min} max={HINT_RANGE.max} step={HINT_RANGE.step} tick={500} major={1000} value={Math.min(HINT_RANGE.max, Math.max(HINT_RANGE.min, leader.helpDelayMs))} onChange={(helpDelayMs) => onChange({ ...leader, helpDelayMs })} />
        </div>
      )}
      {onRemove && <div className="insp-foot">
        {leaders.length < 2 ? (
          <span className="faint small">Your only leader can't be removed.</span>
        ) : (
          <InlineConfirm action="Remove leader…" confirmLabel="Remove" question={`Remove ${leader.name} and its menu?`} onConfirm={onRemove} />
        )}
      </div>}
    </>
  );
}

interface ItemProps {
  item: MenuItem;
  path: string[];
  leader: Leader;
  siblings: MenuItem[];
  profiles: Profile[];
  onChange: (item: MenuItem) => void;
  onDelete: () => void;
  onOpen: () => void;
  physicalKey?: (code: string) => string | null;
  renderDoes?: (id: string, onChoose: (value: string) => void) => ReactNode;
  onDoes?: (value: string) => void;
  /** The Workspaces an Open app item can open on. Left out where Nimble can't manage windows. */
  workspaces?: { id?: string; name: string }[];
  autoFocus?: "key" | "snippet";
  onKeySet?: () => void;
}

const KIND_GROUPS: { group: string; kinds: Kind[] }[] = [
  { group: "Open", kinds: ["app", "folder", "url", "cmd", "snippet", "snippets"] },
  { group: "Bench", kinds: ["launch", "switch", "back", "reapply", "rearrange"] },
  { group: "Menu", kinds: ["menu"] },
];

const KIND_OPTIONS: DropdownOption[] = KIND_GROUPS.flatMap(({ group, kinds }) => kinds.map((kind) => ({
  value: kind,
  label: KINDS.find((entry) => entry.kind === kind)?.does ?? kind,
  group,
  mark: <span className={`dropdown-tile ty-${kind}`}><Icon name={KIND_ICONS[kind]} /></span>,
})));

function OpensOn({ id, value, workspaces, onChange }: { id: string; value: string | undefined; workspaces: { id?: string; name: string }[]; onChange: (opensOn: string | undefined) => void }) {
  const choices = workspaces.filter((workspace): workspace is { id: string; name: string } => !!workspace.id);
  const unknown = !!value && !choices.some((workspace) => workspace.id === value);
  return (
    <div className="field">
      <label htmlFor={id}>Opens on</label>
      <Dropdown id={id} value={value ?? ""} invalid={unknown} describedBy={unknown ? `${id}-warn` : undefined} onChange={(next) => onChange(next || undefined)} options={[
        { value: "", label: "Focused Workspace" },
        ...choices.map((workspace) => ({ value: workspace.id, label: workspace.name })),
        ...(unknown && value ? [{ value, label: "Unknown Workspace", detail: value }] : []),
      ]} />
      {unknown && <div className="chip-note warn" id={`${id}-warn`}><Icon name="warn" /><span>No Workspace has the ID “{value}”. The app opens on the focused Workspace until you choose another.</span></div>}
      <small>When the app isn't running, Nimble switches to this Workspace and opens it there. A running app is shown where it is.</small>
    </div>
  );
}

export function ItemSettings({ item, path, leader, siblings, profiles, onChange, onDelete, onOpen, physicalKey, renderDoes, onDoes, workspaces, autoFocus, onKeySet }: ItemProps) {
  const host = useHost();
  const { platform } = host;
  const ids = useId();
  const [listening, setListening] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const stillHeld = useHeldKeys(platform);
  const apps = useInstalledApps();
  const kind = kindOf(item, platform);
  const duplicate = siblings.filter((sibling) => sibling.key === item.key).length > 1;
  const known = item.type === "workspace" && profiles.some(({ id }) => id === item.profileId);
  const bench = item.type === "workspace" ? profiles.find(({ id }) => id === item.profileId) : undefined;
  const benchRunsCommand = runsCompositorCommand(host, bench ?? {});
  const held = item.type === "submenu" ? countItems(item.items) : 0;
  const [asking, setAsking] = useState<string | null>(null);
  const keyCap = useRef<HTMLButtonElement>(null);
  const [arriving] = useState(autoFocus);
  const [turned, setTurned] = useState(false);
  useEffect(() => {
    if (arriving === "key") keyCap.current?.focus();
  }, [arriving]);
  const convert = (value: string) => {
    const next = KINDS.find((entry) => entry.kind === value)?.kind;
    if (next) onChange(convertItem(item, next, platform, item.type === "workspace" ? profiles.find((p) => p.id === item.profileId)?.name : undefined));
  };
  const changeDoes = (value: string) => {
    setAsking(null);
    setTurned(true);
    (onDoes ?? convert)(value);
  };
  const chooseDoes = (value: string) => (held ? setAsking(value) : changeDoes(value));
  const backToDoes = () => document.getElementById(`${ids}-does`)?.focus({ preventScroll: true });

  const listen = () => {
    setMessage(null);
    if (physicalKey) void readyToRecord(platform).then(() => setListening(true));
    else setListening(true);
  };
  const recordKey = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (!listening) return;
    if (isModifierKey(event.key)) return;
    event.preventDefault();
    if (stillHeld(event)) return;
    if (event.key === "Escape") {
      setListening(false);
      setMessage(null);
      return;
    }
    const unusable = physicalKey && unusableKey(event, platform);
    const key = physicalKey ? physicalKey(registeredCode(event, platform) ?? "") : menuKeyOf(event, platform);
    if (!key || isReservedKey(key)) {
      setMessage(unusable || "Use a letter, number, symbol, F key, arrow or numpad key. Esc, ⌫ and ? are kept for every menu.");
      return;
    }
    if (key !== item.key && siblings.some((sibling) => sibling.key === key)) {
      setMessage(`Another item in this menu already uses “${keyText(key, platform)}”. Press a different key.`);
      return;
    }
    setMessage(null);
    setListening(false);
    const inspector = event.currentTarget.closest("aside");
    onKeySet?.();
    onChange({ ...item, key });
    requestAnimationFrame(() => {
      if (document.activeElement === document.body) inspector?.querySelector<HTMLElement>(".insp-key button")?.focus();
    });
  };

  return (
    <>
      <div className="insp-main">
        <div className="insp-key">
          <button ref={keyCap} type="button" className={`kc lg${duplicate ? " bad" : ""}${listening ? " listening" : ""}`} aria-label={listening ? "Listening. Press the key you want. Esc to stop." : `Key ${isNamedKey(item.key) ? keySpoken(item.key, platform) : item.key}. Click, then press a new key.`} onClick={(event) => {
            event.currentTarget.focus();
            listen();
          }} onKeyDown={recordKey} onBlur={() => setListening(false)}>
            {listening ? "…" : item.key ? keyText(item.key, platform) : "?"}
          </button>
          <div>
            <b>Key</b>
            <small>{listening ? "Press the key you want. Esc to stop." : "Click it, then press a new key"}</small>
          </div>
        </div>
        {duplicate && <p className="msg bad" role="alert"><Icon name="warn" />Another item in this menu uses “{keyText(item.key, platform)}”. Pick a different key.</p>}
        {message && <p className="msg bad" role="alert"><FileText text={message} /></p>}
        <div className="field">
          <label htmlFor={`${ids}-label`}>Label</label>
          <input id={`${ids}-label`} type="text" value={labelOf(item)} autoComplete="off" aria-invalid={!labelOf(item).trim()} aria-describedby={labelOf(item).trim() ? undefined : `${ids}-label-problem`} onChange={(e) => onChange(namedItem(item, e.target.value, !e.target.value.trim()))} />
          {!labelOf(item).trim() && <p id={`${ids}-label-problem`} className="msg bad">{item.type === "submenu" ? "Give the menu a label." : "Give the action a label."}</p>}
        </div>
        <div className="field">
          <label htmlFor={`${ids}-does`}>Does</label>
          {renderDoes ? renderDoes(`${ids}-does`, chooseDoes) : <Dropdown id={`${ids}-does`} value={kind} options={KIND_OPTIONS} onChange={(value) => { if (value !== kind) chooseDoes(value); }} />}
          {asking !== null && held > 0 && <ConfirmBlock confirmLabel={`Change and delete ${held} item${held === 1 ? "" : "s"}`} onConfirm={() => {
            backToDoes();
            changeDoes(asking);
          }} onKeep={() => {
            backToDoes();
            setAsking(null);
          }}>Changing what this menu does deletes everything in it.</ConfirmBlock>}
        </div>
      </div>
      {item.type === "action" && (
        <>
          <TargetFields target={item.action.targets[platform].type === "unavailable" ? blankTarget(kind === "cmd" ? "command" : kind === "folder" || kind === "url" ? kind : "app", platform) : item.action.targets[platform]} platform={platform} typeChoice={false} onChange={(target, pickedName) => {
            const next = { ...item, action: { ...item.action, targets: { ...item.action.targets, [platform]: target } } };
            const known = target.type === "app" ? apps?.find((entry) => sameAppIdentity(entry.app, target.app))?.name : undefined;
            onChange(followsTarget(item) ? namedItem(next, targetLabel(target, pickedName ?? known), true) : { ...next, autoLabel: false });
          }} />
          {kind === "app" && workspaces && (
            <OpensOn id={`${ids}-opens`} value={item.opensOn} workspaces={workspaces} onChange={(opensOn) => {
              const next = { ...item, opensOn };
              if (!opensOn) delete next.opensOn;
              onChange(next);
            }} />
          )}
        </>
      )}
      {item.type === "workspace" && (
        <div className="field">
          <label htmlFor={`${ids}-ws`}>Bench</label>
          <Dropdown id={`${ids}-ws`} value={known ? item.profileId : ""} placeholder={item.profileId ? "Missing Bench" : "Choose a Bench…"} invalid={!!item.profileId && !known} onChange={(profileId) => {
            const profile = profiles.find(({ id }) => id === profileId);
            const autoLabel = followsTarget(item);
            onChange({ ...item, profileId, autoLabel, label: autoLabel ? workspaceLabel(item.mode, profile?.name) : item.label });
          }} options={profiles.map((profile) => ({
            value: profile.id,
            label: profile.name,
            ...(item.mode === "restore" && !restorable(profile) ? { detail: "No layout" } : {}),
          }))} />
          {item.mode === "switch" && <p className="msg">Opens missing apps and keeps open windows in place.</p>}
          {item.mode === "restore" && <p className="msg">Moves windows that are already open. Nothing new opens.</p>}
          {item.mode === "restore" && platform === "linux" && benchRunsCommand && <p className="msg">On Wayland this runs the Bench's compositor command.</p>}
          {!profiles.length && <p className="msg">Make a Bench first, then choose it here.</p>}
        </div>
      )}
      {item.type === "bench" && (
        <p className="msg">
          {item.run === "back"
            ? "Switches back to the previous Bench in this session."
            : "Restores the current Bench's declared window placements."}
        </p>
      )}
      {item.type === "snippet" && <SnippetField value={item.snippet} autoFocus={turned || autoFocus === "snippet"} onChange={(name) => onChange(withSnippet(item, name))} />}
      {item.type === "snippets" && <p className="msg">Lists the snippets for the app in front, then pastes the one you choose. Add them on the Snippets page.</p>}
      {item.type === "submenu" && (
        <>
          <p className="faint small">Holds {held} item{held === 1 ? "" : "s"}.</p>
          <div className="row"><button type="button" className="btn sm" onClick={onOpen}>Open menu<Icon name="chev" /></button></div>
        </>
      )}
      <div className="insp-foot">
        <span className="row tight" aria-label="Key path">
          {leader.trigger.mode === "hyper" ? (
            <kbd className="kc">Hyper + {keyText(path[0], platform)}</kbd>
          ) : <kbd className="kc">{leader.trigger.key ? keyLabel(leader.trigger.key, platform) : "—"}</kbd>}
          {(leader.trigger.mode === "hyper" ? path.slice(1) : path).map((key, i) => <kbd key={i} className="kc">{keyText(key, platform)}</kbd>)}
        </span>
        <InlineConfirm action="Delete…" confirmLabel={`Delete${held ? ` with ${held} item${held === 1 ? "" : "s"}` : ""}`} onConfirm={onDelete} />
      </div>
    </>
  );
}
