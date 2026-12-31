import { useEffect, useId, useState, type KeyboardEvent as ReactKeyboardEvent } from "react";
import { Segmented } from "../app/controls";
import Dropdown from "../app/Dropdown";
import { InlineConfirm } from "../app/forms";
import { Icon } from "../app/icons";
import { readyToRecord } from "../app/keyLayout";
import { keyLabel, modifierLabel } from "../app/keys";
import { useHost } from "../app/platform";
import { liveWorkspaces } from "../live-workspaces/api";
import { parseDesk, shortChord, type DeskBinding } from "../live-workspaces/keyBindings";
import type { ShortcutValue } from "../live-workspaces/tiling";
import { useWorkspaces } from "../workspace/useWorkspaces";
import { leader as request } from "./api";
import { ItemSettings } from "./Inspector";
import KeyboardMap from "./KeyboardMap";
import { convertItem, KINDS, kindOf, type Kind } from "./keymap";
import MenuTree from "./MenuTree";
import { useChoiceOpen } from "./choosing";
import { itemsAt, notSaved, wantsSnippet } from "./navigation";
import { recordedKey, unusableKey } from "./triggers";
import { DEFAULT_HELP_DELAY_MS, DEFAULT_HOLD_MS, type Leader, type MenuItem } from "./types";
import ActionPicker from "./ActionPicker";
import { useHeldKeys } from "./useHeldKeys";
import { rowOptions, workspaceActions, type ActionGroup } from "./workspaceActions";
import { useHeldShift } from "./useHeldShift";
import type { WorkspaceLayerEditor } from "./useWorkspaceLayerEditor";
import { deskCommand, physicalMenuKey, shortcutName, windowCommandOf, WORKSPACE_LAYER_ID, WORKSPACE_LAYER_NAME, workspaceSetLabels, type WorkspaceBinding } from "./workspaceLayerModel";

function editorLeader({ layer }: WorkspaceLayerEditor): Leader {
  return {
    id: WORKSPACE_LAYER_ID, name: WORKSPACE_LAYER_NAME, items: layer.items,
    trigger: { key: layer.modifier, mode: "shortcut", holdMs: DEFAULT_HOLD_MS },
    helpMode: "delayed", helpDelayMs: DEFAULT_HELP_DELAY_MS,
  };
}

const MODIFIER_CODES = { Alt: ["AltLeft", "AltRight"], Control: ["ControlLeft", "ControlRight"], Super: ["MetaLeft", "MetaRight"] };

function stopRecording() {
  void liveWorkspaces({ kind: "recordKeys", recording: false }).catch(() => {});
  void request({ kind: "recordTrigger", enabled: false }).catch(() => {});
}

export function WorkspaceMap({ editor, leaders, onEditKey }: { editor: WorkspaceLayerEditor; leaders: Leader[]; onEditKey: () => void }) {
  const { platform } = useHost();
  const { snapshot, layer, path, shifted, problem, error, saveError, incomplete, goTo } = editor;
  const choiceOpen = useChoiceOpen();
  const manages = platform === "macos" || !!snapshot?.status.capabilities?.management;
  const labels = workspaceSetLabels(layer.modifier, platform);

  useHeldShift({
    ready: manages && !!snapshot && !path.length && !shifted,
    companions: MODIFIER_CODES[layer.modifier],
    onHold: () => editor.setHoldingShift(true),
    onKeep: editor.keepShift,
    onRelease: () => editor.setHoldingShift(false),
  });

  useEffect(() => {
    if (!path.length) return;
    const onKey = (event: KeyboardEvent) => {
      const target = event.target instanceof Element ? event.target : null;
      if (event.key !== "Backspace" || target?.closest("input, textarea, select, .kc.lg, .kc.xl, .dlg, [role='menu']")) return;
      event.preventDefault();
      goTo(path.slice(0, -1));
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  if (!manages) {
    return <p className="sub">{snapshot || editor.loadError ? "Workspace shortcuts work where Nimble manages windows. Other Leader Cuts work here as usual." : "Loading Workspace shortcuts…"}</p>;
  }
  if (!snapshot) return <p role={editor.loadError ? "alert" : "status"}>{editor.loadError ?? "Loading Workspace shortcuts…"}</p>;
  const leader = editorLeader(editor);
  const warning = problem ?? saveError ?? error ?? (editor.autosave && incomplete && !(choiceOpen && wantsSnippet(incomplete)) ? notSaved(incomplete) : null);
  return (
    <>
      {warning && <p role="alert" className="msg bad">{warning}</p>}
      {snapshot.status.shortcutError && <p role="status" className="msg">{snapshot.status.shortcutError}</p>}
      <KeyboardMap
        leader={shifted ? { ...leader, items: [] } : leader}
        leaders={leaders}
        path={path}
        selectedKey={editor.selectedKey}
        adding={editor.adding}
        direction={editor.direction}
        direct={new Map(editor.board.map(({ key, label, name }) => [key, { label, name }]))}
        directOnly={shifted || !editor.opensItems}
        usedKeys={editor.usedKeys}
        shiftKeys={path.length ? undefined : { shown: shifted, onPress: (held) => editor.show(held || !shifted) }}
        heldCodes={layer.enabled ? [...MODIFIER_CODES[layer.modifier], ...(shifted ? ["ShiftLeft", "ShiftRight"] : [])] : []}
        allowAdd={!problem && (editor.opensItems || !path.length)}
        tools={
          <div className="row layer-controls">
            <Segmented<"primary" | "shift"> label="Show Workspace shortcuts" value={shifted ? "shift" : "primary"} size="sm" onChange={(next) => editor.show(next === "shift")}
              options={[{ value: "primary", label: labels.primary }, { value: "shift", label: labels.shift }]} />
            {editor.unsaved && <>
              {!editor.autosave && <button type="button" className="btn ink sm" disabled={!!problem || !!incomplete || editor.saving} title={incomplete ?? undefined} onClick={() => void editor.save()}>Save Workspace shortcuts</button>}
              <button type="button" className="btn ghost sm" disabled={editor.saving} onClick={editor.discard}>Discard changes</button>
            </>}
            {!layer.enabled && <span className="small">The Workspace key is off. <button type="button" className="link-btn" onClick={onEditKey}>Edit Workspace key</button></span>}
          </div>
        }
        onPath={goTo}
        onOpen={(key) => goTo([...path, key])}
        onSelect={(key) => {
          const binding = editor.board.find((entry) => entry.key === key);
          if (binding) editor.selectShortcut(binding.chord);
          else editor.selectItem([...path, key]);
        }}
        onFree={editor.setAdding}
        onAdd={editor.addItem}
        onAddDirect={path.length ? undefined : editor.addShortcut}
        clipboard={editor.clipboard}
        copied={editor.copiedShortcut === null ? null : { label: shortcutName(editor.copiedShortcut), kind: "workspace" }}
        onCopy={(key) => editor.copy(key)}
        onCut={(key) => editor.copy(key, true)}
        onPaste={editor.paste}
        onDelete={editor.remove}
        onMoveKey={problem ? undefined : editor.moveKey}
      />
    </>
  );
}

function ShortcutList({ title, bindings, editor }: { title: string; bindings: WorkspaceBinding[]; editor: WorkspaceLayerEditor }) {
  const { platform } = useHost();
  if (!bindings.length) return null;
  return (
    <ul aria-label={title}>
      {bindings.map(({ chord, name }) => (
        <li key={chord}>
          <div className={`node layer-node${editor.binding?.chord === chord ? " sel" : ""}`} onClick={() => editor.selectShortcut(chord)}>
            <kbd className="kc sm">{keyLabel(chord, platform)}</kbd>
            <span className="node-ic ty-workspace"><Icon name="tiles" /></span>
            <button type="button" className="node-label" aria-current={editor.binding?.chord === chord || undefined}>{name}</button>
          </div>
        </li>
      ))}
    </ul>
  );
}

export function WorkspaceTree({ editor, onEditKey }: { editor: WorkspaceLayerEditor; onEditKey: () => void }) {
  const { platform } = useHost();
  const { profiles } = useWorkspaces();
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const { layer, bindings } = editor;
  const others = bindings.filter(({ grouped }) => !grouped);
  return (
    <>
      <div className="tree-head"><p className="engrave">{WORKSPACE_LAYER_NAME}<span className="count">{bindings.length + layer.items.length}</span></p></div>
      <MenuTree
        leader={editorLeader(editor)}
        profiles={profiles}
        selected={editor.itemPath}
        collapsed={collapsed}
        root={{
          cap: modifierLabel(layer.modifier, platform), name: "Workspace key",
          help: layer.enabled ? `Hold ${modifierLabel(layer.modifier, platform)} and press a key below.` : "Off. Choose it to turn it back on.",
        }}
        onSelect={(next) => (next === "root" ? onEditKey() : editor.selectItem(next))}
        onMove={editor.moveItem}
        onToggle={(next) => setCollapsed((before) => {
          const after = new Set(before);
          const id = JSON.stringify(next);
          if (!after.delete(id)) after.add(id);
          return after;
        })}
      >
        <ShortcutList title="Keys on this map" bindings={bindings.filter(({ grouped }) => grouped)} editor={editor} />
      </MenuTree>
      {others.length > 0 && <div className="tree">
        <p className="engrave">Other shortcuts</p>
        <ShortcutList title="Other shortcuts" bindings={others} editor={editor} />
      </div>}
    </>
  );
}

function actionValue(value: ShortcutValue): string {
  if (typeof value !== "string") return "run";
  const desk = parseDesk(value);
  if (desk) return `desk:${desk.verb}`;
  const command = windowCommandOf(value);
  return command ? `window:${command}` : "other";
}

function actionLabel(groups: ActionGroup[], value: string): string | undefined {
  return groups.flatMap(({ rows }) => rows.flatMap(rowOptions)).find((option) => option.value === value)?.label;
}

function kindChoice(choice: string): Kind | null {
  return KINDS.find(({ kind }) => choice === `kind:${kind}`)?.kind ?? null;
}

function shortcutChoice({ settings, snapshot }: WorkspaceLayerEditor, choice: string, current?: ShortcutValue): ShortcutValue {
  if (choice === "run") return { run: "" };
  const command = choice.slice(choice.indexOf(":") + 1);
  if (choice.startsWith("window:")) return command;
  const desk = typeof current === "string" ? parseDesk(current) : null;
  return deskCommand(settings, command as DeskBinding["verb"], desk?.workspace ?? snapshot?.workspaces[0]?.name ?? "", current);
}

function focusMapKey(key: string) {
  document.querySelector<HTMLElement>(`[aria-label="Keys in this menu"] [data-key="${CSS.escape(key)}"]`)?.focus();
}

function ShortcutSettings({ binding, editor }: { binding: WorkspaceBinding; editor: WorkspaceLayerEditor }) {
  const { platform } = useHost();
  const ids = useId();
  const [recording, setRecording] = useState(false);
  const [ready, setReady] = useState(false);
  const stillHeld = useHeldKeys(platform);
  const { setError, settings, snapshot } = editor;
  const { chord, value } = binding;
  const desk = typeof value === "string" ? parseDesk(value) : null;
  const action = actionValue(value);
  const names = snapshot?.workspaces.map(({ name }) => name) ?? [];
  const known = !desk?.workspace || names.includes(desk.workspace);

  useEffect(() => {
    if (!recording) return;
    let gone = false;
    const started = Promise.allSettled([
      liveWorkspaces({ kind: "recordKeys", recording: true }), request({ kind: "recordTrigger", enabled: true }), readyToRecord(platform),
    ]);
    void started.then((results) => {
      if (gone) return;
      if (results.some(({ status }) => status === "rejected")) {
        setError("Couldn't pause shortcuts for recording. Try again.");
        setRecording(false);
      } else setReady(true);
    });
    const timer = window.setTimeout(() => setRecording(false), 14_000);
    return () => {
      gone = true;
      window.clearTimeout(timer);
      void started.then(stopRecording);
    };
  }, [recording, setError, platform]);

  const record = (event: ReactKeyboardEvent<HTMLButtonElement>) => {
    if (!recording) return;
    event.preventDefault();
    event.stopPropagation();
    if (stillHeld(event)) return;
    if (event.key === "Escape") return setRecording(false);
    const recorded = ready && recordedKey(event, "shortcut", platform);
    if (!recorded) return setError(ready ? unusableKey(event, platform) : null);
    setError(null);
    setRecording(false);
    const inspector = event.currentTarget.closest("aside");
    editor.rebind(chord, shortChord(recorded));
    requestAnimationFrame(() => {
      if (document.activeElement === document.body) inspector?.querySelector<HTMLElement>(".insp-key button")?.focus();
    });
  };
  const convertible = editor.opensItems && binding.grouped && !binding.shifted;
  const groups = workspaceActions({ named: !!names.length || !!desk?.workspace, actions: convertible, run: !convertible || action === "run", platform });
  const choose = (next: string) => {
    const kind = kindChoice(next);
    if (kind) editor.convert(chord, binding.key, kind);
    else editor.setShortcut(chord, shortcutChoice(editor, next, value));
  };

  return (
    <>
      <div className="insp-key">
        <button type="button" className={`kc lg${recording ? " listening" : ""}`} aria-label={recording ? "Press keys…" : `Change shortcut ${keyLabel(chord, platform)}`}
          onClick={(event) => {
            event.currentTarget.focus();
            setError(null);
            setReady(false);
            setRecording(true);
          }} onKeyDown={record} onBlur={() => setRecording(false)}>
          {recording ? "…" : keyLabel(chord, platform)}
        </button>
        <div>
          <b>Shortcut</b>
          <small>{recording ? "Press the new shortcut. Esc to stop." : "Click it, then press a new shortcut"}</small>
        </div>
      </div>
      <div className="field">
        <label htmlFor={`${ids}-does`}>Does</label>
        <ActionPicker id={`${ids}-does`} value={action} label={actionLabel(groups, action) ?? binding.name} groups={groups} onChange={choose} />
      </div>
      {desk?.workspace && (
        <div className="field">
          <label htmlFor={`${ids}-workspace`}>Workspace</label>
          <Dropdown id={`${ids}-workspace`} value={desk.workspace} invalid={!known} onChange={(name) => editor.setShortcut(chord, deskCommand(settings, desk.verb, name, value))} options={[
            ...(known ? [] : [{ value: desk.workspace, label: desk.workspace, detail: "Missing" }]),
            ...names.map((name) => ({ value: name, label: name })),
          ]} />
        </div>
      )}
      {typeof value !== "string" && (
        <div className="field">
          <label htmlFor={`${ids}-run`}>Command</label>
          <input id={`${ids}-run`} type="text" className="mono" value={value.run} autoComplete="off" spellCheck={false} aria-invalid={!value.run.trim()} aria-describedby={value.run.trim() ? undefined : `${ids}-run-problem`} onChange={(event) => editor.setShortcut(chord, { run: event.target.value })} />
          {!value.run.trim() && <p id={`${ids}-run-problem`} className="msg bad">Enter a command to run.</p>}
        </div>
      )}
      <div className="insp-foot">
        <span />
        <InlineConfirm action="Delete…" confirmLabel="Delete" onConfirm={() => {
          editor.removeShortcut(chord);
          if (binding.grouped) focusMapKey(binding.key);
        }} />
      </div>
    </>
  );
}

export function WorkspaceInspector({ editor }: { editor: WorkspaceLayerEditor }) {
  const { profiles } = useWorkspaces();
  const { platform } = useHost();
  const { binding, item, itemPath, layer } = editor;
  const groups = workspaceActions({ named: !!editor.snapshot?.workspaces.length, actions: true, run: false, platform });
  const chooseFor = (path: string[], current: MenuItem, next: string) => {
    const kind = kindChoice(next);
    if (!kind) return editor.replaceItem(path[0], shortcutChoice(editor, next));
    const bench = current.type === "workspace" ? profiles.find(({ id }) => id === current.profileId)?.name : undefined;
    editor.updateItem(path, current, convertItem(current, kind, platform, bench));
  };
  return (
    <fieldset className="layer-fields" disabled={!!editor.problem}>
      {binding ? <ShortcutSettings key={binding.chord} binding={binding} editor={editor} /> : item && itemPath ? (
        <ItemSettings
          key={itemPath.join(" ")}
          item={item}
          path={itemPath}
          leader={editorLeader(editor)}
          profiles={profiles}
          autoFocus={editor.added ? "snippet" : undefined}
          siblings={itemsAt(layer.items, itemPath.slice(0, -1)) ?? []}
          physicalKey={itemPath.length === 1 ? physicalMenuKey : undefined}
          renderDoes={itemPath.length > 1 ? undefined : (id, onChoose) => {
            const kind = `kind:${kindOf(item, platform)}`;
            return <ActionPicker id={id} value={kind} label={actionLabel(groups, kind) ?? ""} groups={groups} onChange={onChoose} />;
          }}
          onDoes={itemPath.length > 1 ? undefined : (next) => chooseFor(itemPath, item, next)}
          onChange={(next) => editor.updateItem(itemPath, item, next)}
          onDelete={() => {
            editor.removeItem(itemPath);
            if (itemPath.slice(0, -1).join(" ") === editor.path.join(" ")) focusMapKey(itemPath[itemPath.length - 1]);
          }}
          onOpen={() => editor.goTo(itemPath)}
        />
      ) : (
        <div className="insp-ph">
          <Icon name="key" />
          <b>Pick a key</b>
          <span>Choose a coloured key on the map or in the list to change it. A dashed key adds something new.</span>
        </div>
      )}
    </fieldset>
  );
}
