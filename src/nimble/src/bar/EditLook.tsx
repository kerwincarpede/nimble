import { useEffect, useRef, useState, type CSSProperties } from "react";
import { Segmented, Switch } from "../app/controls";
import Dialog from "../app/Dialog";
import Dropdown from "../app/Dropdown";
import { Icon } from "../app/icons";
import { useToast } from "../app/toast";
import { rangeFill } from "../focus/highlight";
import type { BarPresetEntry, BarSettingsRequest } from "./api";
import BarPreview, { type BarNumbers } from "./BarPreview";
import { copyName, PRESET_SECTIONS, storedPreset, type PresetField, type PresetValues } from "./preset";
import "../app/settings.css";
import "./edit-look.css";

const SAVE_DELAY = 120;

type Edit = <K extends keyof PresetValues>(key: K, value: PresetValues[K]) => void;

function formatted(value: number, step: number, unit: string): string {
  const digits = step >= 1 ? 0 : step >= 0.1 ? 1 : step >= 0.01 ? 2 : 3;
  return `${value.toFixed(digits)}${unit ? ` ${unit}` : ""}`;
}

function sectionId(title: string): string {
  return `ws-look-${title.toLowerCase().replace(/\s+/g, "-")}`;
}

export function Field({ field, values, locked, onChange, idPrefix = "bar-preset" }: {
  field: PresetField;
  values: PresetValues;
  locked: string | undefined;
  onChange: Edit;
  idPrefix?: string;
}) {
  if (field.kind === "slider") {
    const value = values[field.key];
    const id = `${idPrefix}-${field.key}`;
    return (
      <div className="set-row">
        <div><b><label htmlFor={id}>{field.label}</label></b></div>
        <div className="row-actions bar-preset-slider">
          <input id={id} type="range" min={field.min} max={field.max} step={field.step} value={value} disabled={!!locked} title={locked}
            style={{ "--p": `${rangeFill(value, field.min, field.max)}%` } as CSSProperties}
            onChange={(event) => onChange(field.key, Number(event.currentTarget.value))} />
          <output htmlFor={id}>{formatted(value, field.step, field.unit)}</output>
        </div>
      </div>
    );
  }
  if (field.kind === "choice") return (
    <div className="set-row">
      <div><b>{field.label}</b></div>
      <Segmented<string> label={field.label} size="sm" id={`${idPrefix}-${field.key}`} value={values[field.key]}
        options={field.options.map((option) => ({ ...option, disabled: locked }))}
        onChange={(next) => onChange(field.key, next as PresetValues[typeof field.key])} />
    </div>
  );
  return (
    <div className="set-row">
      <div><b>{field.label}</b><p>{field.description}</p></div>
      <Switch label={field.label} checked={values[field.key]} disabled={!!locked} onChange={(next) => onChange(field.key, next)} />
    </div>
  );
}

export default function EditLook({ look, presets, notched, readings, workspaces, save, onClose }: {
  look: { name: string; readOnly: boolean; values: PresetValues };
  presets: BarPresetEntry[];
  notched: boolean;
  readings: string[];
  workspaces: BarNumbers;
  save: (request: BarSettingsRequest) => Promise<unknown>;
  onClose: () => void;
}) {
  const toast = useToast();
  const [draft, setDraft] = useState<PresetValues>(look.values);
  const [section, setSection] = useState(PRESET_SECTIONS[0].title);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [camera, setCamera] = useState(notched);
  const [opening, setOpening] = useState(0);
  const scroller = useRef<HTMLDivElement>(null);
  const pending = useRef<{ timer: number; request: BarSettingsRequest } | null>(null);
  const renamed = useRef(false);
  const renameButton = useRef<HTMLButtonElement>(null);
  const backToRename = useRef(false);
  const saveNow = useRef(save);
  useEffect(() => { saveNow.current = save; });
  useEffect(() => {
    if (renaming !== null || !backToRename.current) return;
    backToRename.current = false;
    renameButton.current?.focus();
  }, [renaming]);
  const names = presets.map((preset) => preset.name);
  const locked = look.readOnly ? `Duplicate ${look.name} to change it.` : undefined;

  const stored = JSON.stringify(look.values);
  useEffect(() => {
    if (!pending.current) setDraft(JSON.parse(stored) as PresetValues);
  }, [look.name, stored]);

  const flush = () => {
    const waiting = pending.current;
    if (!waiting) return;
    window.clearTimeout(waiting.timer);
    pending.current = null;
    void saveNow.current(waiting.request);
  };
  const flushLast = useRef(flush);
  useEffect(() => () => flushLast.current(), []);

  const edit: Edit = (key, value) => {
    if (look.readOnly) return;
    const next: PresetValues = { ...draft, [key]: value };
    setDraft(next);
    if (pending.current) window.clearTimeout(pending.current.timer);
    pending.current = { request: { preset: { save: { name: look.name, values: storedPreset(next) } } }, timer: window.setTimeout(flush, SAVE_DELAY) };
  };
  const select = (name: string) => {
    flush();
    if (name !== look.name) void save({ preset: { select: name } });
  };
  const duplicate = () => {
    flush();
    const name = copyName(look.name, names);
    void save({ preset: { save: { name, values: storedPreset(draft) }, select: name } });
  };
  const remove = () => {
    flush();
    const gone = { name: look.name, values: storedPreset(draft) };
    void save({ preset: { delete: gone.name } }).then((saved) => {
      if (saved) toast(`Deleted ${gone.name}`, "ok", { label: "Undo", run: () => void saveNow.current({ preset: { save: gone, select: gone.name } }) });
    });
  };
  const startRename = () => {
    renamed.current = false;
    setRenaming(look.name);
  };
  const rename = (keep: boolean) => {
    if (renamed.current) return;
    renamed.current = true;
    const to = renaming?.trim();
    setRenaming(null);
    if (!keep || !to || to === look.name) return;
    flush();
    void save({ preset: { rename: { from: look.name, to } } });
  };
  const jump = (title: string) => {
    setSection(title);
    // scrollIntoView would also scroll the dialog, pushing its header and preview out of view.
    const box = scroller.current;
    const target = document.getElementById(sectionId(title));
    if (!box || !target) return;
    // In very short windows the dialog itself scrolls instead of the list.
    if (getComputedStyle(box).overflowY === "visible") return target.scrollIntoView?.({ block: "start" });
    const margin = parseFloat(getComputedStyle(target).scrollMarginTop) || 0;
    box.scrollTop += target.getBoundingClientRect().top - box.getBoundingClientRect().top - margin;
  };
  const follow = () => {
    const box = scroller.current;
    if (!box) return;
    const top = box.getBoundingClientRect().top + 24;
    const passed = PRESET_SECTIONS.filter(({ title }) => (document.getElementById(sectionId(title))?.getBoundingClientRect().top ?? Infinity) <= top);
    const atEnd = box.scrollTop > 0 && box.scrollTop + box.clientHeight >= box.scrollHeight - 2;
    setSection((atEnd ? PRESET_SECTIONS[PRESET_SECTIONS.length - 1] : passed[passed.length - 1] ?? PRESET_SECTIONS[0]).title);
  };

  return (
    <Dialog title="Edit look" eyebrow="Workspace bar" className="wp-big wp-look-dialog" onClose={onClose}
      headerActions={<div className="wp-look-tools">
        {renaming === null
          ? <Dropdown label="Preset" className="fit" value={look.name} onChange={select}
            options={presets.map(({ name, readOnly }) => ({ value: name, label: name, detail: readOnly ? "Read-only" : undefined }))} />
          : <input type="text" aria-label="Preset name" value={renaming} autoFocus maxLength={40}
            onChange={(event) => setRenaming(event.currentTarget.value)} onBlur={() => rename(true)}
            onKeyDown={(event) => {
              if (event.key !== "Enter" && event.key !== "Escape") return;
              event.preventDefault();
              event.stopPropagation();
              backToRename.current = true;
              rename(event.key === "Enter");
            }} />}
        <button type="button" className="btn sm" onClick={duplicate}>Duplicate</button>
        <button ref={renameButton} type="button" className="btn sm" aria-disabled={look.readOnly || undefined} title={locked}
          onClick={look.readOnly ? undefined : startRename}>Rename</button>
        <button type="button" className="btn sm" aria-disabled={look.readOnly || undefined} title={locked}
          onClick={look.readOnly ? undefined : remove}>Delete</button>
      </div>}
      below={<div className="wp-look-preview">
        <BarPreview values={draft} notched={camera} readings={readings} workspaces={workspaces} size="big" opening={opening} />
        <div className="wp-look-preview-tools">
          <Segmented label="Preview on" size="sm" value={camera ? "notched" : "external"} onChange={(value) => setCamera(value === "notched")}
            options={[{ value: "notched", label: "Notched display" }, { value: "external", label: "External display" }]} />
          <button type="button" className="btn sm ghost" onClick={() => setOpening((count) => count + 1)}><Icon name="play" />Play opening</button>
        </div>
        {look.readOnly && <p className="notice info"><Icon name="lock" /><span>{look.name} is read-only. <button type="button" className="ws-link" onClick={duplicate}>Duplicate it</button> to make your own.</span></p>}
      </div>}
      footer={<><span className="why">Changes show on every bar as you make them.</span><button type="button" className="btn ink" onClick={onClose}>Done</button></>}>
      <div className="wp-look-body">
        <nav className="set-nav wp-look-nav" aria-label="Look sections">
          {PRESET_SECTIONS.map(({ title }) => (
            <button key={title} type="button" className="sn" aria-current={section === title} onClick={() => jump(title)}>{title}</button>
          ))}
        </nav>
        <div ref={scroller} className="wp-look-scroll" onScroll={follow}>
          {PRESET_SECTIONS.map(({ title, fields }) => (
            <section key={title} id={sectionId(title)} className="wp-look-section" aria-label={title}>
              <h3>{title}</h3>
              <div className="set-group wp-look-fields">
                {fields.map((field) => <Field key={field.key} field={field} values={draft} locked={locked} onChange={edit} />)}
              </div>
            </section>
          ))}
        </div>
      </div>
    </Dialog>
  );
}
