import { useEffect, useEffectEvent, useId, useState } from "react";
import Dialog from "../../app/Dialog";
import { Switch } from "../../app/controls";
import Dropdown from "../../app/Dropdown";
import { Icon } from "../../app/icons";
import { useHost } from "../../app/platform";
import { displayState } from "../presentation";
import type { WorkspaceSnapshot } from "../api";
import { allDisplays, effectiveGaps, type DisplayInfo } from "../tiling";
import { ScopeTitle } from "./ScopePicker";
import { joinNames, layoutTitle, levelName, sameLevel, type ZoneLevel } from "./settings";
import { changeDraft, draftSettings, originalLevel, readDraft, resolveDraft, startingDraft, type LevelDraft, type ZoneDraft } from "./draft";
import { areaSummary, isPortrait, zoneGeometry, transpose } from "./geometry";
import ZoneCanvas from "./ZoneCanvas";
import StartFrom from "./StartFrom";
import ZoneSelection from "./ZoneSelection";
import { useHistory } from "./history";
import { useZoneEdits } from "./useZoneEdits";
import { hasDraftChanges, prepareCommit, savedLayoutUsages, scopeKey, sharingQuestions, type Sharing, type ZoneCommit } from "./commit";
import { DragKey, SavedLayouts, type DragKeys } from "./SavedLayouts";
import { cancelZoneOverlay, openZoneOverlay } from "./api";
import { PRESETS, type Zone, type ZoneLayout } from "./presets";
import GapDiagram from "../GapDiagram";
import { setSpacing, spacedGaps, spacingValues } from "./spacing";
import "./zones.css";

export interface ZoneEditorTarget {
  level: ZoneLevel;
  shown?: string | null;
  startOnDisplay?: boolean;
}

function sameZones(a: Zone[], b: Zone[]): boolean {
  return a.length === b.length && a.every((zone, index) => {
    const other = b[index];
    return zone.id === other.id && zone.x === other.x && zone.y === other.y && zone.width === other.width && zone.height === other.height;
  });
}

function whose(level: ZoneLevel | null, displays: DisplayInfo[]) {
  return !level || (!level.workspace && !level.display) ? "the default" : `${levelName(level, displays)}’s`;
}

export default function ZoneEditor({ target, snapshot, onClose, onApply, onReload, onSaveDragKeys }: {
  target: ZoneEditorTarget;
  snapshot: WorkspaceSnapshot;
  onClose: () => void;
  onApply: (base: WorkspaceSnapshot, update: ZoneCommit, undo: ZoneCommit, place: string, done?: string) => Promise<void>;
  onReload?: () => void;
  onSaveDragKeys?: (keys: DragKeys) => Promise<boolean>;
}) {
  const [base, setBase] = useState(snapshot);
  const [reload, setReload] = useState<"asked" | "applied" | "done" | null>(null);
  const { status } = snapshot;
  const { tiling, workspaces } = base;
  const connected = status.displays;
  const connectedIds = new Set(connected.map(({ id }) => id));
  const displays: DisplayInfo[] = allDisplays(connected, status.knownDisplays);
  const main = connected.find(({ primary }) => primary) ?? connected[0];
  const [level, setLevel] = useState(target.level);
  const [previewId, setPreviewId] = useState(target.shown ?? target.level.display ?? main?.id ?? null);
  const [start] = useState(() => startingDraft(target.level, snapshot, displays));
  const history = useHistory<ZoneDraft>(start, start.length ? [[]] : []);
  const [choices, setChoices] = useState<Record<string, Sharing> | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const [removed, setRemoved] = useState<string[]>([]);
  const savedKeys: DragKeys = { zoneDragModifier: tiling?.zoneDragModifier, desktopZoneDragModifier: tiling?.desktopZoneDragModifier };
  const [dragKeys, setDragKeys] = useState<DragKeys>(savedKeys);
  if ((reload === "asked" || reload === "applied") && snapshot.revision !== base.revision) {
    const now = snapshot.tiling;
    if (reload === "asked") setDragKeys({
      zoneDragModifier: dragKeys.zoneDragModifier === savedKeys.zoneDragModifier ? now?.zoneDragModifier : dragKeys.zoneDragModifier,
      desktopZoneDragModifier: dragKeys.desktopZoneDragModifier === savedKeys.desktopZoneDragModifier ? now?.desktopZoneDragModifier : dragKeys.desktopZoneDragModifier,
    });
    setBase(snapshot);
    setReload(reload === "asked" ? "done" : null);
  }
  const draft = history.value;
  const { platform, wayland } = useHost();
  const [overlay, setOverlay] = useState<string | null>(null);
  const shown = level.display ?? (previewId && connectedIds.has(previewId) ? previewId : main?.id ?? null);
  const display = displays.find(({ id }) => id === shown);
  const portrait = isPortrait(display);
  const resolved = resolveDraft(draft, level, base, displays);
  const spacing = resolved.zones.spacing;
  const displayGaps = effectiveGaps(tiling ?? {}, display, displays);
  const gaps = spacedGaps(displayGaps, spacing);
  const geometry = zoneGeometry(display, gaps);
  const overlayReasonId = useId();
  const overlayReason = wayland ? "Editing on the display isn’t available on Wayland."
    : !shown || !connectedIds.has(shown) ? "Connect this display to edit zones on it." : undefined;
  const parent = resolveDraft(draft, level, base, displays, true);
  const patch = readDraft(draft, level);
  const original = originalLevel(level, base, displays);
  const own = draftSettings(patch, original);
  const zones = portrait ? resolved.zones.zones.map(transpose) : resolved.zones.zones;
  const name = levelName(level, displays);
  const active = status.workspaces?.find((row) => row.active && row.displayId === shown)?.name;
  const onDisplay = resolveDraft(draft, { workspace: level.workspace ?? active ?? null, display: shown }, base, displays);
  const zoneWinner = onDisplay.zoneSource;
  const useZones = resolved.layout === "zones";
  const winner = onDisplay.layoutSource;
  const moreSpecific = (source: ZoneLevel | null) => !!source && !sameLevel(level, source) &&
    ((source.workspace !== null && level.workspace === null) || (source.display !== null && level.display === null));
  const stateLine = !level.workspace && !level.display ? "Every display and Workspace uses these unless it has its own."
    : own.zoneLayout || own.geometry ? `${name} has its own zones.`
      : `${name} uses ${whose(resolved.zoneSource, displays)} zones. Change them to give it its own.`;

  const zonesChanged = hasDraftChanges(draft, base, displays);
  const keysChanged = dragKeys.zoneDragModifier !== savedKeys.zoneDragModifier || dragKeys.desktopZoneDragModifier !== savedKeys.desktopZoneDragModifier;
  const savedLayouts = tiling?.zoneLayouts ?? [];
  const inUse = (id: string) => savedLayoutUsages(id, base, displays, draft);
  const deleting = savedLayouts.filter(({ id }) => removed.includes(id) && !inUse(id).length);
  const canApply = zonesChanged || deleting.length > 0 || keysChanged;
  const question = choices && sharingQuestions(draft, base, displays, choices)[0];
  const apply = async (answers: Record<string, Sharing>) => {
    if (saving || overlay) return;
    if (!canApply) {
      onClose();
      return;
    }
    if (sharingQuestions(draft, base, displays, answers).length > 0) {
      setChoices(answers);
      return;
    }
    setChoices(null);
    setSaving(true);
    setError("");
    setReload(null);
    try {
      if (zonesChanged || deleting.length) {
        const { update, undo } = zonesChanged ? prepareCommit(draft, answers, base, displays) : { update: { layouts: [], levels: [] }, undo: { layouts: [], levels: [] } };
        await onApply(base, {
          ...update, layouts: [...update.layouts, ...deleting.map(({ id }) => ({ id, value: null }))],
        }, {
          ...undo, layouts: [...undo.layouts, ...deleting.map((layout) => ({ id: layout.id, value: layout }))],
        }, name, zonesChanged ? undefined : `Deleted ${joinNames(deleting.map((layout) => layout.name))}`);
      }
      if (keysChanged && onSaveDragKeys && !(await onSaveDragKeys(dragKeys))) {
        if (zonesChanged || deleting.length) setReload("applied");
        setError("Nimble couldn’t save the key to hold while dragging. Choose Apply to try again.");
        setSaving(false);
        return;
      }
      onClose();
    } catch (failure) {
      setError(String(failure));
      setSaving(false);
    }
  };
  const close = () => { if (!saving && !overlay) onClose(); };
  const update = (change: Partial<Omit<LevelDraft, "level">>) => {
    if (saving || question || overlay) return;
    setError("");
    history.change((before) => changeDraft(before, level, change));
  };
  const edits = useZoneEdits(zones, geometry, (next) => update({
    geometry: { ...resolved.zones, zones: portrait ? next.map(transpose) : next },
  }));
  const selectLevel = (next: ZoneLevel) => {
    if (saving || question || overlay) return;
    edits.clear();
    if (start.length && draft === start && !sameLevel(level, next)) history.restart([]);
    setLevel(next);
  };
  const editLayout = (change: Partial<ZoneLayout>) => update({ geometry: { ...resolved.zones, ...change } });
  const saveAsNew = () => {
    const names = new Set([...PRESETS, ...(tiling?.zoneLayouts ?? [])].map(({ name }) => name));
    let name = `${resolved.zones.name} copy`;
    for (let index = 2; names.has(name); index += 1) name = `${resolved.zones.name} copy ${index}`;
    editLayout({ id: globalThis.crypto.randomUUID(), name });
  };
  const choose = (id: string) => {
    update({ zoneLayout: id, geometry: undefined });
    edits.clear();
  };

  const startOverlay = () => {
    if (!shown || overlayReason || overlay || question || saving) return;
    setOverlay(shown);
    setError("");
    edits.clear();
    const saved = savedLayouts.filter(({ id }) => !removed.includes(id));
    void openZoneOverlay({
      display: shown,
      title: `Zones for ${level.workspace ?? "every Workspace"} on ${display?.name ?? "every display"}`,
      layout: resolved.zones,
      saved,
      edited: !!own.geometry,
      gaps: displayGaps,
    }, (result) => {
      setOverlay(null);
      if (result.kind !== "done") return;
      const layout = [resolved.zones, ...PRESETS, ...saved].find(({ id }) => id === result.layoutId);
      if (!layout) return;
      if (!result.zones) {
        if (layout.id !== resolved.zones.id || own.geometry) choose(layout.id);
      } else if (layout.id !== resolved.zones.id || !sameZones(result.zones, resolved.zones.zones)) {
        update({ zoneLayout: layout.id, geometry: { ...layout, zones: result.zones } });
      }
    }).catch((failure: unknown) => { setOverlay(null); setError(String(failure)); });
  };
  const openRequestedOverlay = useEffectEvent(startOverlay);
  useEffect(() => {
    if (!target.startOnDisplay) return;
    const frame = requestAnimationFrame(() => openRequestedOverlay());
    return () => cancelAnimationFrame(frame);
  }, [target.startOnDisplay]);
  useEffect(() => {
    if (overlay && !status.displays.some(({ id }) => id === overlay)) {
      void cancelZoneOverlay().catch((failure: unknown) => { setOverlay(null); setError(String(failure)); });
    }
  }, [overlay, status.displays]);

  return <Dialog className="zone-dialog" title={<ScopeTitle level={level} shown={shown} rows={workspaces} displays={displays}
    connectedIds={connectedIds} onWorkspace={(workspace) => selectLevel({ ...level, workspace })}
    onDisplay={(next) => {
      if (saving || question || overlay) return;
      if (next) setPreviewId(next);
      selectLevel({ ...level, display: next });
    }}
    preview={(display) => resolveDraft(draft, { ...level, display }, base, displays).zones}
    displayFor={(row) => displayState(row, status).display?.id}
    hasOwnZones={(row) => {
      const scope = { workspace: row.name, display: level.display };
      const settings = draftSettings(readDraft(draft, scope), originalLevel(scope, base, displays));
      return !!(settings.zoneLayout || settings.geometry);
    }} />}
    below={<div className="zone-state">
      <p>{stateLine}{(own.zoneLayout || own.geometry) && <>{" "}
        <button type="button" className="ws-link" onClick={() => {
          update({ zoneLayout: null, geometry: undefined });
          edits.clear();
        }}>Use {whose(parent.zoneSource, displays)} instead</button>
      </>}</p>
      {onDisplay.layout === "zones" && zoneWinner && moreSpecific(zoneWinner) && <p>
        On {display?.name}, {levelName(zoneWinner, displays)} has its own zones.{" "}
        <button type="button" className="ws-link" onClick={() => selectLevel(zoneWinner)}>Edit those</button>
      </p>}
    </div>}
    headerActions={<div className="zone-history">
      <button type="button" className="icon-btn" aria-label="Undo" title="Undo" disabled={saving || !!question || !!overlay || !history.canUndo} onClick={history.undo}><Icon name="undo" /></button>
      <button type="button" className="icon-btn" aria-label="Redo" title="Redo" disabled={saving || !!question || !!overlay || !history.canRedo} onClick={history.redo}><Icon name="redo" /></button>
    </div>}
    onKeyDown={(event) => {
      if (question && event.key === "Escape") {
        event.preventDefault();
        setChoices(null);
      } else if (!saving && !question && !overlay) history.onKeyDown(event);
    }} onClose={close} scrimCloses={false}
    footer={question ? <>
      <p className="zone-ask" role="status"><Icon name="info" />
        <span>{question.canChangeAll ? <>
          <strong>{question.layout} is also used by {joinNames(question.others)}.</strong>{" "}Change it there too?
        </> : <><strong>{question.layout} already has changes for other levels.</strong>{" "}Save these edits as a copy?</>}</span>
      </p>
      <button type="button" className="btn ghost" onClick={() => setChoices(null)}>Back</button>
      {question.canChangeAll && <button type="button" className="btn" onClick={() => void apply({ ...choices, [scopeKey(question.level)]: "all" })}>
        Change all {question.others.length + 1}
      </button>}
      <button type="button" className="btn ink" onClick={() => void apply({ ...choices, [scopeKey(question.level)]: "only" })}>
        Only {levelName(question.level, displays).replace(/^the default$/, "Default")}
      </button>
    </> : <>
      {error && <p className="zone-ask zone-save-error" role="alert">{error}{error.includes("changed outside Nimble") && <>{" "}
        <button type="button" className="btn sm" onClick={() => {
          setError("");
          setReload("asked");
          onReload?.();
        }}>Reload</button>
      </>}</p>}
      {reload === "done" && <p className="zone-ask" role="status"><Icon name="info" /><span>Reloaded. Your zone changes are still here, so you can apply them.</span></p>}
      {overlay && <p className="zone-ask" role="status"><Icon name="display" />
        <span>Editing on {displays.find(({ id }) => id === overlay)?.name ?? "the display"}. Finish there with Done, or press Esc to cancel.</span>
      </p>}
      <button type="button" className="btn ghost" onClick={close} disabled={saving || !!overlay}>Cancel</button>
      <button type="button" className="btn ink" onClick={() => void apply({})} disabled={saving || !!overlay}>{saving ? "Applying…" : "Apply"}</button>
    </>}>
    <div className="zone-editor-body" inert={saving || !!question || !!overlay}>
      <section className="zone-editor-main" aria-label="Zones">
        <StartFrom current={resolved.zones.id} edited={!!own.geometry} saved={savedLayouts.filter(({ id }) => !removed.includes(id))} portrait={portrait} onChoose={choose} />
        <div className="zone-stage">
          <div className="zone-stage-head">
            <span className="zone-display-name"><Icon name="display" />
              {level.display ? <strong>{display?.name ?? level.display}</strong> : <span className="zone-shown-on">
                <span>Shown on</span>
                <Dropdown label="Shown on" className="sm" value={shown ?? ""} disabled={!connected.length} placeholder="Display preview"
                  onChange={(id) => {
                    setPreviewId(id);
                    edits.clear();
                  }}
                  options={connected.map((screen) => ({ value: screen.id, label: screen.name }))} />
              </span>}
              <small>{geometry.screen.width} × {geometry.screen.height} pt</small>
            </span>
            <div className="zone-use">
              <Switch label="Use zones" checked={useZones} onChange={(on) => update({
                layout: on ? "zones" : original.layout !== "zones" && original.layout ? original.layout : parent.layout === "zones" ? "tiles" : null,
              })} />
              <span><b aria-hidden="true">Use zones</b>
                {level.workspace && level.display && own.layout !== undefined &&
                  <button type="button" className="ws-link" onClick={() => update({ layout: null })}>
                    Use inherited layout ({layoutTitle(parent.layout)})
                  </button>}
                {!useZones && <small>{name === "the default" ? "The default" : name} uses {layoutTitle(resolved.layout)}. These zones are kept for later.</small>}
                {useZones && onDisplay.layout !== "zones" && moreSpecific(winner) && <small>
                  {levelName(winner, displays)} uses {layoutTitle(onDisplay.layout)} when shown here.
                </small>}
              </span>
            </div>
            <button type="button" className="btn" disabled={!!overlayReason || !!overlay} aria-describedby={overlayReason ? overlayReasonId : undefined} onClick={startOverlay}>
              <Icon name="display" /> Edit on {display?.name ?? "the display"}
            </button>
            {overlayReason && <small id={overlayReasonId} className="zone-overlay-reason">{overlayReason}</small>}
          </div>
          <ZoneCanvas zones={zones} geometry={geometry} selected={edits.selected} onSelect={edits.select} onSelectMany={edits.selectMany} onMerge={edits.merge}
            onEdit={(next) => { edits.setMessage(""); edits.commit(next); }} onSplit={edits.split} onKeyEdit={edits.keyEdit} />
          {edits.message && <p className="zone-message" role="status">{edits.message}</p>}
          <section className="zone-spacing" aria-label="Spacing">
            <div className="zone-spacing-head">
              <Switch label="Own spacing for this layout" checked={!!spacing}
                onChange={(on) => editLayout({ spacing: on ? {} : undefined })} />
              <span><b aria-hidden="true">Own spacing for this layout</b>
                <small>{spacing
                  ? `Empty fields use ${display?.name ?? "the display"}’s gaps, shown in grey.`
                  : `${resolved.zones.name} uses ${display?.name ?? "the display"}’s gaps.`}</small>
              </span>
            </div>
            {spacing && <GapDiagram name={resolved.zones.name} label={`Spacing for ${resolved.zones.name}`}
              values={spacingValues(spacing)} shared={displayGaps}
              onCommit={(key, value) => editLayout({ spacing: setSpacing(spacing, key, value) })} />}
            <p className="zone-area-note">{areaSummary(geometry, gaps, display?.name ?? "the display")}</p>
          </section>
        </div>
      </section>
      <aside className="zone-inspector" aria-label="Selection">
        <ZoneSelection layout={resolved.zones} zones={zones} selected={edits.selected} edited={!!own.geometry}
          geometry={geometry} onRename={(name) => editLayout({ name })} onSaveAs={saveAsNew} onSplit={edits.split} onMerge={edits.merge} onRemove={edits.remove}
          onSize={edits.size} onOrder={edits.order} macos={platform === "macos"} />
        <SavedLayouts layouts={savedLayouts} current={resolved.zones.id} removed={removed} usages={inUse}
          onUse={choose} onRemove={(layout) => setRemoved((list) => [...list, layout.id])}
          onRestore={(id) => setRemoved((list) => list.filter((entry) => entry !== id))} />
        {onSaveDragKeys && <DragKey keys={dragKeys} macos={platform === "macos"} onChange={setDragKeys} />}
      </aside>
    </div>
  </Dialog>;
}
