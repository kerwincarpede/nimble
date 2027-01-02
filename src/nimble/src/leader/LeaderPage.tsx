import { useEffect, useRef, useState, type CSSProperties } from "react";
import { Icon, type IconName } from "../app/icons";
import Menu from "../app/Menu";
import HyperMark from "../app/HyperMark";
import { keycapLabel } from "../app/keys";
import { useHost, waylandKeys } from "../app/platform";
import { useToast } from "../app/toast";
import { workspaceLayer } from "../live-workspaces/keyBindings";
import { useWorkspaceSnapshot } from "../live-workspaces/useWorkspaceSnapshot";
import { useWorkspaces } from "../workspace/useWorkspaces";
import { placeCut, type CutToAdd, type PlacedCut } from "./addCut";
import { IDEAS, ideaItems, ideaKeys, type IdeaName } from "./ideas";
import { ItemSettings } from "./Inspector";
import { useBand } from "./band";
import BandSplit from "./BandSplit";
import PanelRow from "./PanelRow";
import HyperDialog from "./HyperDialog";
import { hyperAttentionReason, hyperConfigFromStatus, hyperKeyCap, hyperKeySlotCode, hyperSummary } from "./hyperOptions";
import KeyboardMap from "./KeyboardMap";
import LeaderDialog from "./LeaderDialog";
import { useKeyClipboard } from "./clipboard";
import { freeKeyFor, suggestedKeyFor, insertAt, itemAt, labelOf, moveTo, newItem, pasteKey, pasted, rekey, removeAt, updateAt, type Kind } from "./keymap";
import { keyText } from "./menuKeys";
import MenuTree, { type Drop } from "./MenuTree";
import { followPath, itemsAt, openMenu } from "./navigation";
import { capsLockTapStatusProblem, conflicts, countItems, leaderError, leaderSummary, suggestedTriggers, triggerPhrase } from "./triggers";
import { canonicalLeader, HYPER_LEADER_NAME, leaderName, newLeader, type Leader, type MenuItem } from "./types";
import SaveStatus from "./SaveStatus";
import ShortcutsPanel from "./ShortcutsPanel";
import { useAutosave } from "./useAutosave";
import { useLeaders } from "./useLeaders";
import FileText from "../app/FileText";
import WorkspaceKeyDialog from "./WorkspaceKeyDialog";
import { WorkspaceInspector, WorkspaceMap, WorkspaceTree } from "./WorkspaceLayerPage";
import { useWorkspaceLayerEditor, type WorkspaceLayerDraft, type WorkspaceLayerDraftState } from "./useWorkspaceLayerEditor";
import { WORKSPACE_LAYER_ID, WORKSPACE_LAYER_NAME, WORKSPACE_MODIFIERS } from "./workspaceLayerModel";
import "./leader.css";

export interface LeaderFocus {
  leaderId?: string | null;
  keys?: string[];
  add?: CutToAdd;
}

const answered = new WeakSet<LeaderFocus>();

const pathId = (leader: Leader, path: string[]) => [leader.id, ...path].join(" ");
const NO_FREE_KEY = "This menu has no free key. Change a key or add a menu.";

const ADD_KINDS: { kind: Kind; title: string; text: string; icon: IconName }[] = [
  { kind: "app", title: "Action", text: "Opens an app, folder or website, or runs a command", icon: "app" },
  { kind: "launch", title: "Bench", text: "Launches, switches, goes back or rearranges windows", icon: "launch" },
  { kind: "snippet", title: "Paste a snippet", text: "Pastes one snippet you choose", icon: "paste" },
  { kind: "snippets", title: "Snippets", text: "Finds text you saved and pastes it", icon: "search" },
  { kind: "menu", title: "Menu", text: "Holds more items behind one key", icon: "menu" },
];

export default function LeaderPage({ focus, workspaceLayerDraft }: { focus: LeaderFocus | null; workspaceLayerDraft?: WorkspaceLayerDraftState }) {
  const host = useHost();
  const { platform } = host;
  const { config, saved, status, edit, error, recoveredFrom, reload } = useLeaders();
  // With the keyboard helper running, Wayland captures keys like X11 does.
  const wayland = waylandKeys(host) && !status?.nativeInput;
  const { profiles } = useWorkspaces();
  const toast = useToast();
  const [autosave] = useAutosave();
  const band = useBand();
  const leaders = config?.leaders ?? [];
  const [leaderId, setLeaderId] = useState<string | null>(focus?.leaderId ?? null);
  const localWorkspaceDraft = useState<WorkspaceLayerDraft | null>(null);
  const workspaceDraft = workspaceLayerDraft ?? localWorkspaceDraft;
  const workspaces = useWorkspaceSnapshot();
  const managesWorkspaces = platform === "macos" || !!workspaces.snapshot?.status.capabilities?.management;
  const layerEditor = useWorkspaceLayerEditor(workspaces, workspaceDraft);
  const layer = layerEditor.layer;
  const layerActive = !!workspaces.snapshot && managesWorkspaces && workspaceLayer(workspaces.snapshot.tiling ?? {}).enabled && !workspaces.snapshot.status.shortcutError;
  const showingWorkspaceLayer = leaderId === WORKSPACE_LAYER_ID;
  const [selected, setSelected] = useState<string[] | "root">(focus?.keys ?? "root");
  const [wantedLevel, setLevel] = useState<string[]>(focus?.keys?.slice(0, -1) ?? []);
  const [direction, setDirection] = useState(0);
  const [adding, setAdding] = useState<string | null>(null);
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const [dialog, setDialog] = useState<{ mode: "add" | "edit"; leader: Leader; focus: "name" | "key" } | null>(null);
  const [hyperOpen, setHyperOpen] = useState(false);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [workspaceKeyOpen, setWorkspaceKeyOpen] = useState(false);
  const [wantedCut, setWantedCut] = useState(() => (focus?.add && !answered.has(focus) ? focus.add : null));
  const [placed, setPlaced] = useState<PlacedCut | null>();
  const [arrival, setArrival] = useState<{ at: string; on: "key" | "snippet" } | null>(null);
  const [suggested, setSuggested] = useState<string | null>(null);
  const [clipboard, setClipboard] = useKeyClipboard();
  const centre = useRef<HTMLElement>(null);
  const leader = leaders.find(({ id }) => id === leaderId) ?? leaders[0] ?? null;
  const level = openMenu(leader?.items ?? [], wantedLevel);
  const clashing = conflicts(leaders);
  const hyperLeader = leaders.find((other) => other.trigger.mode === "hyper");
  const isHyper = leader?.trigger.mode === "hyper";

  const shownLevel = useRef(level);
  useEffect(() => {
    shownLevel.current = level;
  });
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const target = event.target instanceof Element ? event.target : null;
      if (event.key !== "Backspace" || !shownLevel.current.length || target?.closest("input, textarea, select, .kc.lg, .kc.xl, .dlg, [role='menu']")) return;
      event.preventDefault();
      setDirection(-1);
      setAdding(null);
      setLevel(shownLevel.current.slice(0, -1));
      setSelected((current) => (current === "root" || current.length <= 1 ? "root" : current.slice(0, -1)));
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const newMain = () => {
    const native = !wayland && (platform !== "linux" || !!status?.nativeInput);
    return newLeader("Main", suggestedTriggers(platform, native, status?.suggestions ?? [], status?.hyper)[0]);
  };
  if (config && wantedCut) {
    const next = placeCut(config.leaders, wantedCut, platform, newMain);
    setWantedCut(null);
    setPlaced(next);
    if (next) {
      setLeaderId(next.leaderId);
      setLevel(next.path.slice(0, -1));
      setSelected(next.path);
      setArrival({ at: next.path.join(" "), on: "key" });
    }
  }
  useEffect(() => {
    if (placed === undefined || !focus || answered.has(focus)) return;
    answered.add(focus);
    if (!placed) toast(NO_FREE_KEY, "warn");
    else if (placed.leaders) edit({ leaders: placed.leaders });
  }, [placed, focus, edit, toast]);

  if (!config) {
    return (
      <div className="loading" role="status">
        {error ? (
          <>
            <p><FileText text={error} /></p>
            <button type="button" className="btn" onClick={reload}>Try again</button>
          </>
        ) : "Loading Leader Cuts…"}
      </div>
    );
  }

  const setLeader = (next: Leader) => edit({ leaders: leaders.map((l) => (l.id === next.id ? next : l)) });
  const setItems = (items: MenuItem[]) => leader && setLeader({ ...leader, items });
  const goTo = (path: string[]) => {
    setDirection(path.length > level.length ? 1 : path.length < level.length ? -1 : 0);
    setLevel(path);
    setAdding(null);
    setCollapsed((before) => {
      const next = new Set(before);
      path.forEach((_, i) => next.delete(JSON.stringify(path.slice(0, i + 1))));
      return next;
    });
    if (selected === "root" || selected.slice(0, -1).join(" ") !== path.join(" ")) setSelected(path.length ? path : "root");
  };
  const select = (path: string[] | "root") => {
    setAdding(null);
    setArrival(null);
    setSelected(path);
    if (path === "root") return;
    const parent = path.slice(0, -1);
    if (parent.join(" ") !== level.join(" ")) {
      setDirection(parent.length > level.length ? 1 : -1);
      setLevel(parent);
    }
  };
  const chooseLeader = (id: string) => {
    setLeaderId(id);
    setSelected("root");
    setLevel([]);
    setAdding(null);
    setDirection(1);
  };
  const chooseHyper = () => {
    setHyperOpen(false);
    if (hyperLeader) {
      chooseLeader(hyperLeader.id);
    } else {
      const next = newLeader(HYPER_LEADER_NAME, { key: "Hyper", mode: "hyper" });
      edit({ leaders: [...leaders, next] });
      chooseLeader(next.id);
    }
  };
  const addLeader = () => setDialog({ mode: "add", leader: newLeader(`Leader ${leaders.length + 1}`), focus: "name" });
  const main = !isHyper && leader ? leader : leaders.find(({ trigger }) => trigger.mode !== "hyper");
  const ensureMain = () => {
    if (main) return chooseLeader(main.id);
    const next = newMain();
    edit({ leaders: [next, ...leaders] });
    chooseLeader(next.id);
  };
  const openShortcuts = () => {
    ensureMain();
    setShortcutsOpen(true);
  };
  const editLeader = (which: Leader, focus: "name" | "key" = "name") => {
    if (which.trigger.mode === "hyper") {
      if (status?.hyper?.supported && !wayland) setHyperOpen(true);
    }
    else setDialog({ mode: "edit", leader: which, focus });
  };
  const confirmLeader = (next: Leader) => {
    const normalizedNext = canonicalLeader(next);
    if (dialog?.mode === "add") {
      edit({ leaders: [...leaders, normalizedNext] });
      chooseLeader(normalizedNext.id);
      toast(autosave ? `Added ${normalizedNext.name}` : `Added ${normalizedNext.name}. Save to keep it.`, "info");
    } else {
      const current = leaders.find(({ id }) => id === next.id);
      if (!current) {
        toast(`${dialog?.leader.name || "This leader"} was removed outside Nimble, so your changes to it weren't kept.`, "warn");
      } else {
        const currentDescription = current.description?.trim() || undefined;
        const changed =
          current.name !== normalizedNext.name
          || currentDescription !== normalizedNext.description
          || current.trigger.key !== normalizedNext.trigger.key
          || current.trigger.mode !== normalizedNext.trigger.mode
          || current.trigger.holdMs !== normalizedNext.trigger.holdMs
          || current.helpMode !== normalizedNext.helpMode
          || current.helpDelayMs !== normalizedNext.helpDelayMs;
        if (changed) {
          setLeader(canonicalLeader({ ...normalizedNext, items: current.items }));
        }
      }
    }
    setDialog(null);
  };
  const removeLeader = (which: Leader) => {
    edit({ leaders: leaders.filter(({ id }) => id !== which.id) });
    setDialog(null);
    if (which.id === leader?.id) {
      setLeaderId(null);
      setSelected("root");
      setLevel([]);
    }
    toast(autosave ? `Removed ${which.name}` : `Removed ${which.name}. Save to keep it removed.`, "info");
  };
  const addItem = (kind: Kind, key?: string) => {
    if (!leader) return;
    const menu = !key && selected !== "root" && itemAt(leader.items, selected)?.type === "submenu" ? selected : level;
    const siblings = itemsAt(leader.items, menu) ?? [];
    const free = key ?? suggestedKeyFor(siblings, kind);
    if (!free) {
      toast(NO_FREE_KEY, "warn");
      return;
    }
    setItems(insertAt(leader.items, menu, newItem(kind, free, platform)));
    setLevel(menu);
    setSelected([...menu, free]);
    setAdding(null);
    setArrival(kind === "snippet" ? { at: [...menu, free].join(" "), on: "snippet" } : null);
    setSuggested(kind === "snippet" && !key ? pathId(leader, [...menu, free]) : null);
  };
  const keyedByName = (item: MenuItem, next: MenuItem, at: string[]): MenuItem => {
    if (!leader || item.type !== "snippet" || item.snippet || next.type !== "snippet" || !next.snippet || suggested !== pathId(leader, at)) return next;
    const others = (itemsAt(leader.items, at.slice(0, -1)) ?? []).filter((other) => other !== item);
    return { ...next, key: freeKeyFor(others, next.snippet) || next.key };
  };
  const move = (from: string[], drop: Drop) => {
    if (!leader) return;
    const moved = moveTo(leader.items, from, drop.menu, drop.index);
    if (!moved) return;
    setSuggested(null);
    setItems(moved.items);
    if (selected !== "root" && selected.join(" ") === from.join(" ")) return select(moved.path);
    setLevel(followPath(level, from, moved.path));
    if (selected !== "root") setSelected(followPath(selected, from, moved.path));
  };
  const deleteKey = (key: string) => {
    if (!leader) return;
    const [items, removed] = removeAt(leader.items, [...level, key]);
    if (!removed) return;
    setItems(items);
    setSelected(level.length ? level : "root");
    toast(autosave ? `Deleted ${labelOf(removed)}` : `Deleted ${labelOf(removed)}. Save to keep it deleted.`, "info");
  };
  const copyKey = (key: string, cut = false) => {
    if (!leader) return;
    const item = itemAt(leader.items, [...level, key]);
    if (!item) return;
    setClipboard(item);
    if (cut) {
      setItems(removeAt(leader.items, [...level, key])[0]);
      setSelected(level.length ? level : "root");
      toast(`Cut ${labelOf(item)}. Right-click a key and choose Paste to put it there.`, "info");
    } else {
      toast(`Copied ${labelOf(item)}`, "info");
    }
  };
  const pasteKeyAt = (key: string | null) => {
    if (!leader || !clipboard) return;
    setSuggested(null);
    const siblings = itemsAt(leader.items, level) ?? [];
    const replaced = key ? siblings.find((item) => item.key === key) : undefined;
    if (key && replaced) {
      setItems(updateAt(leader.items, [...level, key], pasted(clipboard, key)));
      setSelected([...level, key]);
      setAdding(null);
      toast(`Replaced ${labelOf(replaced)} with ${labelOf(clipboard)}`, "info");
      return;
    }
    const free = pasteKey(siblings, clipboard, key);
    if (!free) {
      toast(NO_FREE_KEY, "warn");
      return;
    }
    setItems(insertAt(leader.items, level, pasted(clipboard, free)));
    setSelected([...level, free]);
    setAdding(null);
    toast(`Pasted ${labelOf(clipboard)} on ${keyText(free, platform)}`, "info");
  };
  const moveKey = (from: string, to: string) => {
    if (!leader) return;
    const moved = rekey(leader.items, level, from, to);
    if (!moved) return;
    setSuggested(null);
    const item = itemAt(leader.items, [...level, from]);
    setItems(moved.items);
    setSelected([...level, to]);
    if (item) {
      toast(moved.swapped
        ? `Swapped ${labelOf(item)} and ${labelOf(moved.swapped)}`
        : `Moved ${labelOf(item)} to ${keyText(to, platform)}`, "info");
    }
  };
  const fill = (idea: IdeaName) => {
    if (!leader) return;
    const items = ideaItems(idea, profiles, platform, host.wayland);
    const title = IDEAS.find(({ name }) => name === idea)?.title ?? leader.name;
    const generic = /^(Untitled|Leader \d+)$/.test(leader.name);
    setLeader({ ...leader, items, name: generic ? title : leader.name });
    setSelected(items[0] ? [items[0].key] : "root");
    setLevel([]);
    setDirection(1);
    toast(`${generic ? title : leader.name} filled with ${items.length} key${items.length === 1 ? "" : "s"}. Change any of them${autosave ? "" : ", then save"}.`);
  };

  const selectedItem = leader && selected !== "root" ? itemAt(leader.items, selected) : undefined;
  const levelItems = leader ? itemsAt(leader.items, level) ?? [] : [];
  const savedOf = (id: string | undefined) => saved?.leaders.find((other) => other.id === id) ?? null;
  const target = selectedItem?.type === "submenu" ? selectedItem.label : level.length && leader ? labelOf(itemAt(leader.items, level) as MenuItem) : null;

  const hyperSupported = !wayland && !!status?.hyper?.supported;
  const hyperConfigured = hyperSupported && !!status?.hyper?.enabled;
  const hyperKey = hyperConfigured && status?.hyper ? {
    cap: hyperKeyCap(hyperConfigFromStatus(status.hyper).key, platform),
    summary: hyperSummary(status.hyper, platform),
    attention: hyperAttentionReason(status.hyper, status.nativeInput, platform),
  } : null;
  const hyperCap = hyperConfigured && status?.hyper ? keycapLabel(hyperKeySlotCode(hyperConfigFromStatus(status.hyper).key), platform).replace("⇪ ", "") : "Hyper";
  const hyperLine = (count: number) => count ? `${count} shortcut${count === 1 ? "" : "s"}` : "No shortcuts yet";

  return (
    <div className="lc" style={{ "--band": band.value } as CSSProperties}>
      {shortcutsOpen && <ShortcutsPanel leaders={leaders} hyper={hyperSupported && (hyperConfigured || !!hyperLeader?.items.length)}
        hyperPlace={hyperConfigured && status?.hyper?.active ? hyperKeySlotCode(hyperConfigFromStatus(status.hyper).key) : null} start={main?.id ?? null}
        profiles={profiles} workspaces={managesWorkspaces ? workspaces.snapshot?.workspaces : undefined}
        onLeaders={(next) => edit({ leaders: next })} onClose={() => setShortcutsOpen(false)} />}
      <PanelRow panel="leaders" first={
        <aside className="lc-left" aria-label="Leaders">
          <div className="lp-head">
            <h1 tabIndex={-1}>Leader Cuts</h1>
          </div>
          <p className="lc-intro">Each leader is a key that opens its own menu. {hyperSupported && "Hold Hyper with a key to run a shortcut."}</p>
          {recoveredFrom && <p className="notice warn file-notice" role="status"><Icon name="warn" /><span>Opened the last good copy of your configuration. <FileText text={recoveredFrom} /></span></p>}
          <ul className="leaders" aria-label="Leaders">
            <li className={`ldr-row${showingWorkspaceLayer ? " on" : ""}`}>
              <button type="button" className={`ldr${showingWorkspaceLayer ? " sel" : ""}`} aria-current={showingWorkspaceLayer} onClick={() => chooseLeader(WORKSPACE_LAYER_ID)}>
                <kbd className="kc sm layer-cap">{platform === "macos" ? WORKSPACE_MODIFIERS.find(({ value }) => value === layer.modifier)?.name : <Icon name="key" />}</kbd>
                <span className="ldr-txt"><b>{WORKSPACE_LAYER_NAME}</b><small>{layerEditor.unsaved ? "Unsaved changes" : layer.enabled ? "Built in" : "Off"}</small></span>
                <span className={`live${layerActive ? "" : " off"}`} />
              </button>
              {workspaces.snapshot && managesWorkspaces && <button type="button" className="icon-btn ldr-edit" aria-label="Edit Workspace key" title="Edit Workspace key" onClick={() => setWorkspaceKeyOpen(true)}>
                <Icon name="gear" />
              </button>}
            </li>
            {leaders.map((other, i) => {
              const problem = capsLockTapStatusProblem(other.trigger, platform, wayland, status)
                ?? (other.trigger.mode !== "hyper" && status?.refused?.includes(other.id) ? status.error : null);
              const hyperError = other.trigger.mode === "hyper" ? leaderError(status, other.id) : null;
              const active = other.trigger.mode === "hyper" ? status?.hyper?.active : !!other.trigger.key && !problem;
              return (
                <li key={other.id} className={`ldr-row${!showingWorkspaceLayer && other.id === leader?.id ? " on" : ""}`} style={{ "--i": i } as CSSProperties}>
                  <button type="button" className={`ldr${!showingWorkspaceLayer && other.id === leader?.id ? " sel" : ""}`} aria-current={!showingWorkspaceLayer && other.id === leader?.id} onClick={() => chooseLeader(other.id)}>
                    <kbd className={`kc sm${other.trigger.mode === "hyper" ? " hyper-keycap" : other.trigger.key ? "" : " empty"}`}>{other.trigger.mode === "hyper" ? <><HyperMark size={14} />{hyperCap}</> : other.trigger.key ? keycapLabel(other.trigger.key, platform) : "—"}</kbd>
                    <span className="ldr-txt">
                      <b>{leaderName(other) || "Unnamed"}</b>
                      {other.description?.trim() && (
                        <span className="ldr-desc" title={other.description.trim()}>{other.description.trim()}</span>
                      )}
                      {other.trigger.mode === "hyper" ? (
                        <small title={hyperKey ? `Hyper key: ${hyperKey.cap} · ${hyperKey.summary}` : undefined}>{hyperLine(countItems(other.items))}</small>
                      ) : (
                        <small>{other.trigger.key ? leaderSummary(other) : `No key yet · ${countItems(other.items) ? `${countItems(other.items)} item${countItems(other.items) === 1 ? "" : "s"}` : "empty"}`}</small>
                      )}
                      {other.trigger.mode === "hyper" && (hyperKey?.attention || !status?.hyper?.active) && (
                        <span className="ldr-desc ldr-warn">{hyperKey?.attention ?? status?.hyper?.error ?? "Hyper is not active on this computer. Your shortcuts are kept."}</span>
                      )}
                      {problem && <span className="ldr-desc ldr-warn">{problem}</span>}
                      {hyperError && (
                        <span className="ldr-err" role="alert">{hyperError}</span>
                      )}
                    </span>
                    {clashing.has(other.id) ? (
                      <span className="wi-warn" title="Another leader uses the same key" aria-label="Another leader uses the same key"><Icon name="warn" /></span>
                    ) : other.trigger.mode === "hyper" && hyperKey?.attention ? (
                      <span className="wi-warn" title={hyperKey.attention} aria-label="Hyper key needs attention"><Icon name="warn" /></span>
                    ) : (
                      <span className={`live${active ? "" : " off"}`} title={problem ?? (other.trigger.mode === "hyper" && active ? "Hyper key is active" : undefined)} />
                    )}
                  </button>
                  {other.trigger.mode === "hyper" ? (
                    hyperSupported && <button type="button" className="icon-btn ldr-edit" aria-label="Configure Hyper key" title="Configure Hyper key" onClick={() => setHyperOpen(true)}>
                      <Icon name="gear" />
                    </button>
                  ) : (
                    <button type="button" className="icon-btn ldr-edit" aria-label={`Edit ${other.name || "unnamed leader"}`} title="Edit leader" onClick={() => editLeader(other)}>
                      <Icon name="edit" />
                    </button>
                  )}
                </li>
              );
            })}
            {hyperConfigured && !hyperLeader && (
              <li className="ldr-row">
                <button type="button" className="ldr" aria-label="Hyper Key, no shortcuts yet. Click to assign keys." onClick={chooseHyper}>
                  <kbd className="kc sm hyper-keycap"><HyperMark size={14} />{hyperCap}</kbd>
                  <span className="ldr-txt">
                    <b>{HYPER_LEADER_NAME}</b>
                    <small title={hyperKey ? `Hyper key: ${hyperKey.cap} · ${hyperKey.summary}` : undefined}>{hyperLine(0)}</small>
                    {hyperKey?.attention && <span className="ldr-desc ldr-warn">{hyperKey.attention}</span>}
                  </span>
                  {hyperKey?.attention ? (
                    <span className="wi-warn" title={hyperKey.attention} aria-label="Hyper key needs attention"><Icon name="warn" /></span>
                  ) : (
                    <span className="live" title="Hyper key is active" />
                  )}
                </button>
                <button type="button" className="icon-btn ldr-edit" aria-label="Configure Hyper key" title="Configure Hyper key" onClick={() => setHyperOpen(true)}>
                  <Icon name="gear" />
                </button>
              </li>
            )}
          </ul>
          <div className="lp-assign">
            <button type="button" className="btn ink sm" onClick={openShortcuts}><Icon name="key" />Shortcuts</button>
            <button type="button" className="btn sm" onClick={addLeader}><Icon name="plus" />Add leader</button>
          </div>
          {hyperSupported && !hyperConfigured && !hyperLeader && (
            <div><button type="button" className="btn sm" onClick={() => setHyperOpen(true)}>Configure Hyper key</button></div>
          )}
          <SaveStatus />
        </aside>
      } second={
        <section ref={centre} className="lc-centre" aria-label="Keyboard map">
          {showingWorkspaceLayer ? <WorkspaceMap editor={layerEditor} leaders={leaders} onEditKey={() => setWorkspaceKeyOpen(true)} /> : leader ? (
            <KeyboardMap
              leader={leader}
              leaders={leaders}
              path={level}
              selectedKey={selected !== "root" && selected.slice(0, -1).join(" ") === level.join(" ") ? selected[selected.length - 1] : null}
              adding={adding}
              direction={direction}
              onPath={goTo}
              onSelect={(key) => select([...level, key])}
              onOpen={(key) => goTo([...level, key])}
              onFree={setAdding}
              onAdd={(key, kind) => addItem(kind, key)}
              onHyper={hyperConfigured ? chooseHyper : undefined}
              hyper={hyperConfigured ? (status?.hyper?.key ?? "capsLock") : false}
              hyperIncludeShift={status?.hyper?.includeShift ?? true}
              clipboard={clipboard}
              onCopy={(key) => copyKey(key)}
              onCut={(key) => copyKey(key, true)}
              onPaste={pasteKeyAt}
              onDelete={deleteKey}
              onMoveKey={moveKey}
            />
          ) : (
            <div className="insp-ph">
              <Icon name="key" />
              <b>No leaders yet</b>
              <span>A leader is a key, such as {platform === "macos" ? "Right ⌘" : "Ctrl+Alt+Space"}, that opens a menu of your own. Choose Add leader to make one.</span>
            </div>
          )}
        </section>
      } />
      {(showingWorkspaceLayer ? workspaces.snapshot : leader) && <BandSplit band={band} />}
      {showingWorkspaceLayer && workspaces.snapshot && managesWorkspaces && (
        <PanelRow panel="inspector" first={
          <section className="lc-tree" aria-label="Menu tree"><WorkspaceTree editor={layerEditor} onEditKey={() => setWorkspaceKeyOpen(true)} /></section>
        } second={
          <aside className="lc-insp" aria-label="Inspector"><WorkspaceInspector editor={layerEditor} /></aside>
        } />
      )}
      {leader && !showingWorkspaceLayer && (
        <PanelRow panel="inspector" first={
          <section className="lc-tree" aria-label="Menu tree">
            <div className="tree-head">
              <p className="engrave">{leaderName(leader)}{isHyper ? "" : " menu"}{leader.items.length > 0 && <span className="count">{countItems(leader.items)}</span>}</p>
              <Menu label={`Add${target ? ` to ${target}` : ""}`} className="btn sm" align="end" floating popClassName="add-pop"
                items={ADD_KINDS.map(({ kind, title, text, icon }) => ({ label: title, detail: text, icon, onSelect: () => addItem(kind) }))}>
                <Icon name="plus" />
                Add{target ? ` to ${target}` : ""}
              </Menu>
            </div>
            <MenuTree
              leader={leader}
              hyperKey={hyperKey?.cap}
              profiles={profiles}
              selected={selected}
              collapsed={collapsed}
              onSelect={(path) => {
                select(path);
                if (path === "root" && !isHyper) editLeader(leader, "key");
              }}
              onMove={move}
              onToggle={(path) => setCollapsed((before) => {
                const next = new Set(before);
                const id = JSON.stringify(path);
                if (!next.delete(id)) next.add(id);
                return next;
              })}
            />
            {!leader.items.length && (
              <div className="ideas">
                <div>
                  <h2>{isHyper ? "What should Hyper do?" : `What should ${leader.trigger.key ? triggerPhrase(leader.trigger, platform) : leader.name} do?`}</h2>
                  <p className="sub">{isHyper ? "Click a dashed key on the map to assign a Hyper shortcut. Hold Hyper and press that key to run its action. A menu opens for the next key." : "This leader's menu is empty. Pick a starting point and change any key afterwards, or click a dashed key on the map to start from scratch."}</p>
                </div>
                {!isHyper && <div className="idea-grid">
                  {IDEAS.map((idea) => (
                    <button key={idea.name} type="button" className="idea" disabled={idea.name === "workspaces" && !profiles.length} onClick={() => fill(idea.name)}>
                      <span className="ihd"><span className={`tyb ty-${idea.icon === "launch" ? "launch" : idea.icon === "folder" ? "folder" : "url"}`}><Icon name={idea.icon} /></span><b>{idea.title}</b></span>
                      <small>{idea.name === "workspaces" && !profiles.length ? "Make a Bench first, then give each one a key here." : idea.text}</small>
                      <span className="ikeys">{ideaKeys(idea.name, profiles, platform, host.wayland).map((key, i) => <kbd key={i} className="kc xs">{key}</kbd>)}</span>
                    </button>
                  ))}
                </div>}
              </div>
            )}
          </section>
        } second={
          <aside className="lc-insp" aria-label="Inspector">
            {selected !== "root" && selectedItem ? (
              <ItemSettings
                key={`${leader.id}-${selected.join(" ")}`}
                item={selectedItem}
                path={selected}
                leader={leader}
                siblings={itemsAt(leader.items, selected.slice(0, -1)) ?? []}
                profiles={profiles}
                autoFocus={arrival?.at === selected.join(" ") ? arrival.on : undefined}
                workspaces={managesWorkspaces ? workspaces.snapshot?.workspaces : undefined}
                onKeySet={() => setSuggested(null)}
                onChange={(wanted) => {
                  const next = keyedByName(selectedItem, wanted, selected);
                  setItems(updateAt(leader.items, selected, next));
                  if (next.key === selectedItem.key) return;
                  const renamed = [...selected.slice(0, -1), next.key];
                  if (next !== wanted) setArrival({ at: renamed.join(" "), on: "snippet" });
                  setLevel(followPath(level, selected, renamed));
                  setSelected(renamed);
                }}
                onDelete={() => {
                  const items = removeAt(leader.items, selected)[0];
                  const remaining = openMenu(items, level);
                  setItems(items);
                  setLevel(remaining);
                  setSelected(remaining.length ? remaining : "root");
                  if (selected.slice(0, -1).join(" ") === level.join(" ")) {
                    centre.current?.querySelector<HTMLElement>(`[data-key="${CSS.escape(selected[selected.length - 1])}"]`)?.focus();
                  }
                  toast(autosave ? `Deleted ${labelOf(selectedItem)}` : `Deleted ${labelOf(selectedItem)}. Save to keep it deleted.`, "info");
                }}
                onOpen={() => goTo(selected)}
              />
            ) : (
              <div className="insp-ph">
                <Icon name="key" />
                <b>Pick a key</b>
                <span>Choose a coloured key on the map or an item in the tree to change it. A dashed key adds something new.</span>
                {levelItems.length === 0 && level.length > 0 && <span>This menu is empty.</span>}
              </div>
            )}
          </aside>
        } />
      )}
      {workspaceKeyOpen && <WorkspaceKeyDialog editor={layerEditor} onApplied={() => { if (!autosave) chooseLeader(WORKSPACE_LAYER_ID); }} onClose={() => setWorkspaceKeyOpen(false)} />}
      {hyperOpen && hyperSupported && status?.hyper && <HyperDialog hyper={status.hyper} nativeInput={status.nativeInput} leaders={leaders} onClose={() => setHyperOpen(false)} />}
      {dialog && (
        <LeaderDialog
          key={`${dialog.mode}-${dialog.leader.id}`}
          mode={dialog.mode}
          leader={dialog.leader}
          leaders={leaders}
          status={status}
          savedLeader={dialog.mode === "edit" ? savedOf(dialog.leader.id) : null}
          focus={dialog.focus}
          onConfirm={confirmLeader}
          onRemove={() => removeLeader(dialog.leader)}
          onClose={() => setDialog(null)}
        />
      )}
    </div>
  );
}
