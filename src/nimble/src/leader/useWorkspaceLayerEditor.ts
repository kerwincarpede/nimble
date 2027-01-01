import { useCallback, useEffect, useMemo, useRef, useState, type Dispatch, type SetStateAction } from "react";
import { useHost } from "../app/platform";
import { useToast } from "../app/toast";
import { liveWorkspaces, saveTiling } from "../live-workspaces/api";
import { chordId, workspaceActionChords, workspaceLayer } from "../live-workspaces/keyBindings";
import type { StyleContext } from "../live-workspaces/keyStyles";
import { resetKeys, undoShortcuts, type ShortcutChange } from "../live-workspaces/resetKeys";
import type { ShortcutValue, TilingSettings } from "../live-workspaces/tiling";
import type { useWorkspaceSnapshot } from "../live-workspaces/useWorkspaceSnapshot";
import { useKeyClipboard } from "./clipboard";
import { insertAt, itemAt, labelOf, moveTo, newItem, pasted, pasteKey, rekey, removeAt, updateAt, type Kind } from "./keymap";
import { keyText } from "./menuKeys";
import { mergeEdits } from "./mergeEdits";
import type { Drop } from "./MenuTree";
import { followPath, itemsAt, menuProblem, openMenu } from "./navigation";
import type { MenuItem } from "./types";
import { AUTOSAVE_DELAY_MS, useAutosave } from "./useAutosave";
import { deskCommand, directChord, freeKeyProblem, itemKeyProblem, moveWorkspaceKey, rebindWorkspaceShortcut, setShortcut, shortcutName, withWorkspaceLayer, workspaceBindings } from "./workspaceLayerModel";

type LeaderKeys = { name: string; key: string }[];

export interface WorkspaceLayerDraft {
  settings: TilingSettings;
  folder: string;
  base: TilingSettings;
}

export type WorkspaceLayerDraftState = [WorkspaceLayerDraft | null, Dispatch<SetStateAction<WorkspaceLayerDraft | null>>];

type Selected = { chord: string } | { path: string[]; added?: boolean } | null;

const CHANGED_TOO = "Workspace shortcuts you edited were also changed somewhere else. Discard your changes, then make them again.";
const FREE_KEYS = [..."abcdefghijklmnopqrstuvwxyz0123456789"];

function chordsOf(settings: TilingSettings): Set<string> {
  return new Set([...Object.keys(settings.shortcuts?.direct ?? {}).map(chordId), ...workspaceActionChords(settings)]);
}

function unfinished(settings: TilingSettings, saved: TilingSettings, leaderKeys: LeaderKeys): string | null {
  if (Object.values(settings.shortcuts?.direct ?? {}).some((value) => typeof value !== "string" && !value.run.trim())) return "Enter a command to run.";
  const [chords, savedChords] = [chordsOf(settings), chordsOf(saved)];
  const clash = leaderKeys.find(({ key }) => chords.has(chordId(key)) && !savedChords.has(chordId(key)));
  if (clash) return `${clash.name} in Leader Cuts now uses one of these keys. Change one of them.`;
  return menuProblem(workspaceLayer(settings).items, undefined, workspaceLayer(saved).items);
}

export function useWorkspaceLayerEditor(workspaces: ReturnType<typeof useWorkspaceSnapshot>, [draft, setDraft]: WorkspaceLayerDraftState) {
  const { platform } = useHost();
  const toast = useToast();
  const [autosave] = useAutosave();
  const { snapshot, error: loadError, accept } = workspaces;
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [wantedPath, setPath] = useState<string[]>([]);
  const [selected, setSelected] = useState<Selected>(null);
  const [adding, setAdding] = useState<string | null>(null);
  const [chosenShift, setChosenShift] = useState(false);
  const [holdingShift, setHoldingShift] = useState(false);
  const shifted = chosenShift || holdingShift;
  const [direction, setDirection] = useState(0);
  const [clipboard, setClipboard] = useKeyClipboard();
  const [copiedAfter, setCopiedAfter] = useState<{ value: ShortcutValue; clipboard: MenuItem | null } | null>(null);
  const copiedShortcut = copiedAfter && copiedAfter.clipboard === clipboard ? copiedAfter.value : null;

  const opensItems = platform === "macos";
  const merged = useMemo(() => draft && snapshot ? mergeEdits(draft.base, draft.settings, snapshot.tiling ?? {}) : null, [draft, snapshot]);
  const settings = merged ?? draft?.settings ?? snapshot?.tiling ?? {};
  const leaderKeys = snapshot?.leaderKeys ?? [];
  const layer = workspaceLayer(settings);
  const path = openMenu(layer.items, wantedPath);
  const bindings = workspaceBindings(settings);
  const board = path.length ? [] : bindings.filter((binding) => binding.grouped && binding.shifted === shifted);
  const items = itemsAt(layer.items, path) ?? [];
  const folderChanged = !!draft && !!snapshot && draft.folder !== snapshot.folder;
  const problem = loadError ?? snapshot?.problem ?? (folderChanged ? "The configuration folder changed. Discard these edits before changing Workspace shortcuts here." : draft && snapshot && !merged ? CHANGED_TOO : null);
  const incomplete = draft ? unfinished(settings, snapshot?.tiling ?? {}, leaderKeys) : null;
  const held = problem ?? saveError ?? incomplete;

  const latest = useRef({ draft, snapshot, accept, saveable: false });
  const busy = useRef(false);
  const gone = useRef(false);
  useEffect(() => {
    latest.current = { draft, snapshot, accept, saveable: autosave && !!snapshot && !held };
  });

  const save = useCallback(async (): Promise<boolean> => {
    const { draft: target, snapshot: current } = latest.current;
    if (!target || !current || busy.current) return false;
    busy.current = true;
    setSaving(true);
    setSaveError(null);
    let again = false;
    try {
      const value = mergeEdits(target.base, target.settings, current.tiling ?? {});
      if (!value) throw CHANGED_TOO;
      const { revision } = await saveTiling(value, current.revision, true);
      const rebase = (next: WorkspaceLayerDraft | null) => (!next || next === target ? null : { ...next, base: value });
      const pending = latest.current;
      setDraft(rebase);
      if (pending.snapshot) pending.accept({ ...pending.snapshot, revision, tiling: value });
      if (gone.current) {
        latest.current = { ...pending, draft: rebase(pending.draft), snapshot: pending.snapshot && { ...pending.snapshot, revision, tiling: value } };
        again = pending.saveable && !!latest.current.draft;
      }
      return true;
    } catch (failure) {
      setSaveError(String(failure));
      return false;
    } finally {
      busy.current = false;
      setSaving(false);
      if (again) void saveAgain.current();
    }
  }, [setDraft]);
  const saveAgain = useRef(save);
  useEffect(() => {
    saveAgain.current = save;
  }, [save]);

  const ready = autosave && !!snapshot && !!draft && !saving && !held;
  useEffect(() => {
    if (!ready) return;
    const timer = setTimeout(() => void save(), AUTOSAVE_DELAY_MS);
    return () => clearTimeout(timer);
  }, [ready, draft, save]);
  useEffect(() => {
    gone.current = false;
    return () => {
      gone.current = true;
      if (latest.current.saveable) void saveAgain.current();
    };
  }, []);

  const change = (next: TilingSettings) => {
    if (!snapshot || problem) return;
    setError(null);
    setSaveError(null);
    setDraft((before) => ({ settings: next, folder: before?.folder ?? snapshot.folder, base: snapshot.tiling ?? {} }));
  };
  const changeNow = useRef(change);
  const settingsNow = useRef(settings);
  useEffect(() => {
    changeNow.current = change;
    settingsNow.current = settings;
  });
  const undoReset = async (reset: ShortcutChange) => {
    if (!gone.current) return changeNow.current(undoShortcuts(settingsNow.current, reset));
    if (latest.current.draft) return setDraft((held) => held && { ...held, settings: undoShortcuts(held.settings, reset) });
    const now = await liveWorkspaces({ kind: "load" });
    await saveTiling(undoShortcuts(now.tiling ?? {}, reset), now.revision, true);
  };
  const resetAll = (context: StyleContext) => {
    const reset = { before: settings, after: resetKeys(settings, context).settings };
    change(reset.after);
    toast(autosave ? "Keys reset." : "Keys reset. Save to keep them.", "ok", {
      label: "Undo", run: () => void undoReset(reset).catch((failure: unknown) => toast(String(failure).replace(/^Error: /, ""), "warn")),
    });
  };
  const changeItems = (next: MenuItem[]) => change(withWorkspaceLayer(settings, { ...layer, items: next }));
  const apply = (result: { settings: TilingSettings } | { problem: string }): boolean => {
    if ("problem" in result) {
      setError(result.problem);
      return false;
    }
    change(result.settings);
    return true;
  };
  const reset = () => {
    setError(null);
    setAdding(null);
    setSelected(null);
  };
  const chooseSet = (nextShifted: boolean) => {
    setChosenShift(nextShifted);
    setHoldingShift(false);
  };
  const keepShift = () => {
    if (holdingShift) chooseSet(true);
  };
  const goTo = (next: string[]) => {
    reset();
    if (next.length) chooseSet(false);
    setDirection(Math.sign(next.length - path.length));
    setPath(next);
  };
  const show = (nextShifted: boolean) => {
    goTo([]);
    setDirection(0);
    chooseSet(nextShifted);
  };
  const selectShortcut = (chord: string) => {
    const binding = bindings.find((entry) => entry.chord === chord);
    if (binding?.grouped && (path.length || holdingShift || binding.shifted !== shifted)) show(binding.shifted);
    reset();
    setSelected({ chord });
  };
  const selectItem = (next: string[]) => {
    const parent = next.slice(0, -1);
    if (shifted) show(false);
    if (parent.join(" ") !== path.join(" ")) goTo(parent);
    reset();
    setSelected({ path: next });
  };
  const at = (key: string) => {
    const binding = board.find((entry) => entry.key === key);
    const item = !binding && !shifted ? items.find((entry) => entry.key === key) : undefined;
    return { binding, item, name: binding?.name ?? (item ? labelOf(item) : "") };
  };
  const without = (key: string): TilingSettings => {
    const { binding } = at(key);
    if (binding) return setShortcut(settings, binding.chord, null);
    return withWorkspaceLayer(settings, { ...layer, items: removeAt(layer.items, [...path, key])[0] });
  };
  const keyProblem = (key: string) => (path.length ? null : freeKeyProblem(settings, key, shifted, leaderKeys, platform));
  const refuse = (reason: string | null) => {
    if (!reason) return false;
    setAdding(null);
    setError(reason);
    return true;
  };
  const place = (base: TilingSettings, key: string, value: ShortcutValue | MenuItem, onShift = shifted) => {
    reset();
    if (typeof value !== "string" && "key" in value) {
      const current = workspaceLayer(base);
      change(withWorkspaceLayer(base, { ...current, items: insertAt(current.items, path, value) }));
      setSelected({ path: [...path, key], added: true });
    } else {
      const chord = directChord(layer.modifier, key, onShift);
      change(setShortcut(base, chord, value));
      setSelected({ chord });
    }
  };

  const remove = (key: string) => {
    const { name } = at(key);
    if (!name) return;
    change(without(key));
    reset();
    toast(autosave ? `Deleted ${name}` : `Deleted ${name}. Save to keep it deleted.`, "info");
  };
  const copy = (key: string, cut = false) => {
    const { binding, item, name } = at(key);
    if (binding) setCopiedAfter({ value: binding.value, clipboard });
    else if (item) {
      setCopiedAfter(null);
      setClipboard(item);
    } else return;
    if (cut) {
      change(without(key));
      reset();
    }
    toast(cut ? `Cut ${name}. Right-click a key and choose Paste to put it there.` : `Copied ${name}`, "info");
  };
  const canPaste = copiedShortcut !== null ? !path.length : !!clipboard && !shifted && opensItems;
  const paste = (wanted: string | null) => {
    const value = copiedShortcut ?? clipboard;
    if (!value || !canPaste) return;
    const replaced = wanted ? at(wanted).name : "";
    const likely = copiedShortcut === null && clipboard ? clipboard.key : null;
    const key = wanted ?? (path.length && clipboard ? pasteKey(items, clipboard) : [...(likely ? [likely] : []), ...FREE_KEYS].find((free) => !keyProblem(free)));
    if (!key) return toast("This menu has no free key. Change a key or add a menu.", "warn");
    if (!replaced && refuse(keyProblem(key))) return;
    place(replaced ? without(key) : settings, key, copiedShortcut ?? pasted(value as MenuItem, key));
    const name = copiedShortcut !== null ? shortcutName(copiedShortcut) : labelOf(value as MenuItem);
    toast(replaced ? `Replaced ${replaced} with ${name}` : `Pasted ${name} on ${keyText(key, platform)}`, "info");
  };
  const moveKey = (from: string, to: string) => {
    const moved = at(from);
    const target = at(to).name;
    if (path.length) {
      const next = rekey(layer.items, path, from, to);
      if (!next) return;
      changeItems(next.items);
    } else if (!apply(moveWorkspaceKey(settings, from, to, shifted, leaderKeys, platform))) return;
    setSelected(moved.binding ? { chord: directChord(layer.modifier, to, shifted) } : { path: [...path, to] });
    toast(target ? `Swapped ${moved.name} and ${target}` : `Moved ${moved.name} to ${keyText(to, platform)}`, "info");
  };
  const moveItem = (from: string[], drop: Drop) => {
    const moved = moveTo(layer.items, from, drop.menu, drop.index);
    if (!moved) return;
    if (!drop.menu.length && from.length > 1) {
      const reason = itemKeyProblem(settings, moved.path[0], leaderKeys, layer.items, platform);
      if (refuse(reason)) return;
    }
    changeItems(moved.items);
    if (selected && "path" in selected && selected.path.join(" ") === from.join(" ")) {
      setDirection(0);
      if (drop.menu.length) chooseSet(false);
      setPath(drop.menu);
      setSelected({ path: moved.path });
      return;
    }
    setPath(followPath(path, from, moved.path));
    if (selected && "path" in selected) setSelected({ path: followPath(selected.path, from, moved.path) });
  };
  const addItem = (key: string, kind: Kind) => {
    if (!refuse(keyProblem(key))) place(settings, key, newItem(kind, key, platform));
  };
  const addShortcut = (key: string) => {
    if (refuse(keyProblem(key))) return;
    const first = snapshot?.workspaces[0]?.name;
    place(settings, key, deskCommand(settings, first ? "switch" : "next", first ?? ""));
  };
  const updateItem = (at: string[], item: MenuItem, next: MenuItem) => {
    if (next.key !== item.key) {
      const siblings = (itemsAt(layer.items, at.slice(0, -1)) ?? []).filter((other) => other !== item);
      const reason = at.length === 1
        ? itemKeyProblem(settings, next.key, leaderKeys, siblings, platform)
        : siblings.some(({ key }) => key === next.key) ? "Another item in this menu already uses this key." : null;
      if (refuse(reason)) return;
    }
    changeItems(updateAt(layer.items, at, next));
    setSelected({ path: [...at.slice(0, -1), next.key] });
  };
  const removeItem = (at: string[]) => {
    changeItems(removeAt(layer.items, at)[0]);
    reset();
  };
  const rebind = (chord: string, next: string) => {
    if (!apply(rebindWorkspaceShortcut(settings, chord, next, leaderKeys, platform))) return;
    const binding = workspaceBindings(setShortcut({ shortcuts: { workspaceLayer: layer } }, next, "back")).find((entry) => entry.chord === next);
    if (binding?.grouped && (holdingShift || binding.shifted !== shifted)) show(binding.shifted);
    setSelected({ chord: next });
  };
  const convert = (chord: string, key: string, kind: Kind) => {
    const base = setShortcut(settings, chord, null);
    const reason = itemKeyProblem(base, key, leaderKeys, layer.items, platform);
    if (!refuse(reason)) place(base, key, newItem(kind, key, platform));
  };
  const replaceItem = (key: string, value: ShortcutValue) => place(withWorkspaceLayer(settings, { ...layer, items: removeAt(layer.items, [key])[0] }), key, value, false);
  const discard = () => {
    goTo([]);
    setSaveError(null);
    setDraft(null);
  };

  const binding = selected && "chord" in selected ? bindings.find(({ chord }) => chord === selected.chord) : undefined;
  const itemPath = selected && "path" in selected ? selected.path : null;
  const bindingKey = binding?.grouped && binding.shifted === shifted ? binding.key : null;
  const itemKey = itemPath && !shifted ? itemPath[itemPath.length - 1] : null;
  const usedKeys = path.length ? [] : [...new Set([...layer.items.map(({ key }) => key), ...bindings.filter(({ grouped }) => grouped).map(({ key }) => key)])];
  return {
    snapshot, loadError, opensItems, settings, layer, leaderKeys, bindings, board, path, shifted, adding, direction, binding, itemPath,
    added: !!selected && "path" in selected && !!selected.added,
    item: itemPath ? itemAt(layer.items, itemPath) : undefined,
    selectedKey: bindingKey ?? itemKey, usedKeys,
    draft, autosave, saving, problem, incomplete, error, saveError, unsaved: !!draft && (!autosave || !!held),
    clipboard: canPaste ? clipboard : null, copiedShortcut: canPaste ? copiedShortcut : null,
    setAdding: (key: string | null) => {
      if (key) keepShift();
      setAdding(key);
    },
    keepShift, setHoldingShift, setError, change, goTo, show, reset, selectShortcut, selectItem, remove, copy, paste, moveKey, moveItem, addItem, addShortcut,
    updateItem, removeItem, rebind, convert, replaceItem, discard, save,
    resetKeys: resetAll,
    setShortcut: (chord: string, value: ShortcutValue) => change(setShortcut(settings, chord, value)),
    removeShortcut: (chord: string) => { change(setShortcut(settings, chord, null)); reset(); },
  };
}

export type WorkspaceLayerEditor = ReturnType<typeof useWorkspaceLayerEditor>;
