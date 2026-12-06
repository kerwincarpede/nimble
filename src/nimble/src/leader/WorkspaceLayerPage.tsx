import { useEffect, useState, type Dispatch, type KeyboardEvent, type SetStateAction } from "react";
import { Segmented } from "../app/controls";
import Dialog from "../app/Dialog";
import { keyLabel, modifierLabel } from "../app/keys";
import { useHost } from "../app/platform";
import { useToast } from "../app/toast";
import { liveWorkspaces, saveTiling } from "../live-workspaces/api";
import { shortChord, workspaceLayer } from "../live-workspaces/keyBindings";
import type { TilingSettings, WorkspaceModifier } from "../live-workspaces/tiling";
import { useWorkspaceSnapshot } from "../live-workspaces/useWorkspaceSnapshot";
import { useWorkspaces } from "../workspace/useWorkspaces";
import { leader as request } from "./api";
import { ItemSettings } from "./Inspector";
import KeyboardMap from "./KeyboardMap";
import { insertAt, itemAt, newItem, removeAt, updateAt, type Kind } from "./keymap";
import { itemsAt } from "./navigation";
import { recordedKey } from "./triggers";
import { DEFAULT_HELP_DELAY_MS, DEFAULT_HOLD_MS, type Leader } from "./types";
import { changeWorkspaceModifier, itemKeyProblem, physicalMenuKey, rebindWorkspaceShortcut, restoreWorkspaceDefaults, withWorkspaceLayer, workspaceBindings, WORKSPACE_LAYER_ID, WORKSPACE_LAYER_NAME } from "./workspaceLayerModel";

export interface WorkspaceLayerDraft {
  settings: TilingSettings;
  folder: string;
  revision: string;
}

export type WorkspaceLayerDraftState = [WorkspaceLayerDraft | null, Dispatch<SetStateAction<WorkspaceLayerDraft | null>>];

const MODIFIER_CODES: Record<string, WorkspaceModifier> = {
  AltLeft: "Alt", AltRight: "Alt", ControlLeft: "Control", ControlRight: "Control", MetaLeft: "Super", MetaRight: "Super",
};

function stopRecording() {
  void liveWorkspaces({ kind: "recordKeys", recording: false }).catch(() => {});
  void request({ kind: "recordTrigger", enabled: false }).catch(() => {});
}

export default function WorkspaceLayerPage({ leaders, onLeader, draftState }: {
  leaders: Leader[];
  onLeader: (id: string) => void;
  draftState: WorkspaceLayerDraftState;
}) {
  const { platform } = useHost();
  const { profiles } = useWorkspaces();
  const toast = useToast();
  const mac = platform === "macos";
  const { snapshot, error: loadError, accept } = useWorkspaceSnapshot(mac);
  const [draft, setDraft] = draftState;
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [path, setPath] = useState<string[]>([]);
  const [itemPath, setItemPath] = useState<string[] | null>(null);
  const [adding, setAdding] = useState<string | null>(null);
  const [mapping, setMapping] = useState<"primary" | "shift">("primary");
  const [directKey, setDirectKey] = useState<string | null>(null);
  const [recording, setRecording] = useState<"modifier" | "chord" | null>(null);
  const [ready, setReady] = useState(false);
  const [resetting, setResetting] = useState(false);

  useEffect(() => {
    if (!recording) return;
    let gone = false;
    const started = Promise.allSettled([
      liveWorkspaces({ kind: "recordKeys", recording: true }), request({ kind: "recordTrigger", enabled: true }),
    ]);
    void started.then((results) => {
      if (gone) return;
      if (results.some(({ status }) => status === "rejected")) {
        setError("Could not pause shortcuts for recording. Try again.");
        setRecording(null);
      } else setReady(true);
    });
    const timer = window.setTimeout(() => setRecording(null), 14_000);
    return () => {
      gone = true;
      window.clearTimeout(timer);
      void started.then(stopRecording);
    };
  }, [recording]);

  if (!mac) return <p className="sub">Workspace shortcuts run on macOS. Other Leader Cuts work here as usual.</p>;
  if (!snapshot) return <p role={loadError ? "alert" : "status"}>{loadError ?? "Loading Workspace shortcuts…"}</p>;
  const settings = draft?.settings ?? snapshot.tiling ?? {};
  const layer = workspaceLayer(settings);
  const allBindings = workspaceBindings(settings);
  const boardBindings = allBindings.filter(({ grouped, shifted }) => grouped && shifted === (mapping === "shift"));
  const otherBindings = allBindings.filter(({ grouped }) => !grouped);
  const direct = allBindings.find(({ chord }) => chord === directKey);
  const item = itemPath && itemAt(layer.items, itemPath);
  const editor: Leader = {
    id: WORKSPACE_LAYER_ID, name: WORKSPACE_LAYER_NAME, items: mapping === "shift" ? [] : layer.items,
    trigger: { key: layer.modifier, mode: "shortcut", holdMs: DEFAULT_HOLD_MS },
    helpMode: "delayed", helpDelayMs: DEFAULT_HELP_DELAY_MS,
  };
  const folderChanged = !!draft && draft.folder !== snapshot.folder;
  const problem = loadError ?? snapshot.problem ?? (folderChanged ? "The configuration folder changed. Discard these edits before changing Workspace shortcuts here." : null);
  const blocked = !!problem || saving;
  const reset = resetting ? restoreWorkspaceDefaults(settings, snapshot.workspaces.map(({ name }) => name), snapshot.leaderKeys) : null;

  const change = (next: TilingSettings) => {
    setError(null);
    setDraft({ settings: next, folder: snapshot.folder, revision: draft?.revision ?? snapshot.revision });
  };
  const changeItems = (items: Leader["items"]) => change(withWorkspaceLayer(settings, { ...layer, items }));
  const updateDirect = (original: string, chord: string | null) => {
    const result = rebindWorkspaceShortcut(settings, original, chord, snapshot.leaderKeys);
    if ("problem" in result) setError(result.problem);
    else {
      change(result.settings);
      setDirectKey(chord);
    }
  };
  const startRecording = (kind: "modifier" | "chord") => {
    setError(null);
    setReady(false);
    setRecording(kind);
  };
  const record = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (!recording) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.repeat) return;
    if (event.key === "Escape") return setRecording(null);
    if (!ready) return;
    if (recording === "modifier") {
      const modifier = MODIFIER_CODES[event.code];
      if (!modifier) return setError("Press Option, Control or Command. Esc cancels.");
      setRecording(null);
      if (modifier === layer.modifier) return;
      const result = changeWorkspaceModifier(settings, modifier, snapshot.leaderKeys);
      if ("problem" in result) setError(result.problem);
      else change(result.settings);
    } else if (direct) {
      const chord = recordedKey(event, "shortcut");
      if (!chord) return;
      setRecording(null);
      updateDirect(direct.chord, shortChord(chord));
    }
  };
  const choosePath = (next: string[]) => {
    setPath(next);
    setAdding(null);
    setItemPath(null);
  };
  const save = async () => {
    if (!draft) return;
    setSaving(true);
    setError(null);
    try {
      const { revision } = await saveTiling(draft.settings, draft.revision, true);
      accept({ ...snapshot, revision, tiling: draft.settings });
      setDraft(null);
      toast("Workspace shortcuts saved.");
    } catch (failure) {
      setError(String(failure));
    } finally {
      setSaving(false);
    }
  };

  return (
    <>
      <div className="map-head">
        <div className="map-title">
          <h2>{WORKSPACE_LAYER_NAME}</h2>
          <p className="sub">Hold {modifierLabel(layer.modifier, platform)} and press a key. Workspace actions need window management; other actions can run while it’s paused.</p>
        </div>
        <label className="row tight"><input type="checkbox" checked={layer.enabled} disabled={blocked} onChange={(event) => change(withWorkspaceLayer(settings, { ...layer, enabled: event.target.checked }))} /> Enable Workspace shortcuts</label>
      </div>
      <div className="row layer-controls">
        <button type="button" className={`btn${recording === "modifier" ? " listening" : ""}`} disabled={blocked} onClick={() => startRecording("modifier")} onKeyDown={record} onBlur={() => setRecording(null)}>
          {recording === "modifier" ? "Press Option, Control or Command…" : <>Change modifier <kbd className="kc xs">{modifierLabel(layer.modifier, platform)}</kbd></>}
        </button>
        <button type="button" className="btn" disabled={blocked || !!recording} onClick={() => setResetting(true)}>Restore Workspace defaults…</button>
        {draft && <>
          <button type="button" className="btn ink" disabled={blocked || !!recording} onClick={() => void save()}>Save Workspace shortcuts</button>
          <button type="button" className="btn ghost" disabled={saving || !!recording} onClick={() => { setDraft(null); setError(null); choosePath([]); }}>Discard changes</button>
        </>}
      </div>
      {problem && <p role="alert" className="msg bad">{problem}</p>}
      {error && !direct && !item && <p role="alert" className="msg bad">{error}</p>}
      {snapshot.status.shortcutError && <p role="status" className="msg">{snapshot.status.shortcutError}</p>}
      <Segmented<"primary" | "shift"> label="Show Workspace shortcuts" value={mapping} size="sm" onChange={(next) => { setMapping(next); choosePath([]); }}
        options={[{ value: "primary", label: modifierLabel(layer.modifier, platform) }, { value: "shift", label: modifierLabel(`${layer.modifier}+Shift`, platform) }]} />
      <KeyboardMap leader={editor} leaders={leaders} path={path} selectedKey={itemPath?.[itemPath.length - 1] ?? direct?.key ?? null} adding={adding} direction={0}
        direct={new Map(path.length ? [] : boardBindings.map(({ key, label }) => [key, label]))}
        allowAdd={mapping === "primary" && !blocked} onLeader={onLeader} onPath={choosePath} onOpen={(key) => choosePath([...path, key])}
        onSelect={(key) => {
          setError(null);
          setAdding(null);
          const binding = !path.length && boardBindings.find((entry) => entry.key === key);
          if (binding) setDirectKey(binding.chord);
          else setItemPath([...path, key]);
        }}
        onFree={setAdding}
        onAdd={(key: string, kind: Kind) => {
          if (!path.length) {
            const problem = itemKeyProblem(settings, key, snapshot.leaderKeys, layer.items);
            if (problem) { setAdding(null); return setError(problem); }
          }
          changeItems(insertAt(layer.items, path, newItem(kind, key, platform)));
          setAdding(null);
          setItemPath([...path, key]);
        }} />
      {otherBindings.length > 0 && <div className="layer-other">
        <h3>Other Workspace shortcuts</h3>
        <p className="sub">These use other modifiers, so changing or turning off this layer leaves them alone.</p>
        <div className="row layer-controls">{otherBindings.map(({ chord, label }) => (
          <button key={chord} type="button" className="btn" onClick={() => { setError(null); setDirectKey(chord); }}>
            <kbd className="kc xs">{keyLabel(chord, platform)}</kbd> {label}
          </button>
        ))}</div>
      </div>}
      {direct && <Dialog title={direct.label} eyebrow={WORKSPACE_LAYER_NAME} onClose={() => { setDirectKey(null); setRecording(null); setError(null); }}>
        <div className="dlg-body">
          <button type="button" aria-label={recording ? "Press keys…" : `Change shortcut ${keyLabel(direct.chord, platform)}`} data-autofocus className={`kc lg${recording ? " listening" : ""}`} disabled={blocked} onClick={() => startRecording("chord")} onKeyDown={record} onBlur={() => setRecording(null)}>
            {recording ? "Press keys…" : keyLabel(direct.chord, platform)}
          </button>
          <p className="sub">Choose the key, then press the new shortcut. Esc cancels.</p>
          {error && <p role="alert" className="msg bad">{error}</p>}
          <button type="button" className="btn ghost danger" disabled={blocked} onClick={() => updateDirect(direct.chord, null)}>Clear shortcut</button>
        </div>
      </Dialog>}
      {item && itemPath && <Dialog title="Edit shortcut" eyebrow={WORKSPACE_LAYER_NAME} onClose={() => { setError(null); setItemPath(null); }}>
        <div className="dlg-body layer-item">
          {error && <p role="alert" className="msg bad">{error}</p>}
          <fieldset disabled={blocked}>
            <ItemSettings key={itemPath.join(" ")} item={item} path={itemPath} leader={editor} profiles={profiles} siblings={itemsAt(layer.items, itemPath.slice(0, -1)) ?? []}
              physicalKey={itemPath.length === 1 ? physicalMenuKey : undefined}
              onChange={(next) => {
                if (next.key !== item.key) {
                  const problem = itemPath.length === 1
                    ? itemKeyProblem(settings, next.key, snapshot.leaderKeys, layer.items.filter((other) => other !== item))
                    : (itemsAt(layer.items, itemPath.slice(0, -1)) ?? []).some(({ key }) => key === next.key) ? "Another item in this menu already uses this key." : null;
                  if (problem) return setError(problem);
                }
                changeItems(updateAt(layer.items, itemPath, next));
                setItemPath([...itemPath.slice(0, -1), next.key]);
              }}
              onDelete={() => { changeItems(removeAt(layer.items, itemPath)[0]); setItemPath(null); }}
              onOpen={() => choosePath(itemPath)} />
          </fieldset>
        </div>
      </Dialog>}
      {reset && <Dialog title="Restore Workspace defaults?" onClose={() => setResetting(false)} footer={
        <>
          <button type="button" className="btn ghost" onClick={() => setResetting(false)}>Cancel</button>
          {"settings" in reset && <button type="button" className="btn ink" onClick={() => { change(reset.settings); choosePath([]); setResetting(false); }}>Restore defaults</button>}
        </>
      }>
        <div className="dlg-body">
          <p>This turns the layer on with Option and restores the suggested Workspace keys. Custom actions and other direct shortcuts stay.</p>
          {"problem" in reset ? <p role="alert">{reset.problem}</p> : !!reset.skipped?.length && <>
            <p>These keys are already taken and won’t change:</p>
            <ul>{reset.skipped.map((reason) => <li key={reason}>{reason}</li>)}</ul>
          </>}
        </div>
      </Dialog>}
    </>
  );
}
