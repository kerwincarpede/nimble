import { useId, useLayoutEffect, useRef, useState, type FormEvent } from "react";
import { Icon } from "../../../app/icons";
import { moveRadio } from "../../../app/radioGroup";
import { useToast } from "../../../app/toast";
import type { FocusStyle } from "../../../bar/api";
import { currentChoice, deletePreset, MAX_PRESET_NAME, PRESETS, presetLook, presetNameProblem, savePreset, type HighlightSettings, type Look } from "../../../focus/highlight";

const YOURS = "Your changes";

function Chip({ name, hint, checked, reachable, onChoose, onDelete }: {
  name: string;
  hint: string;
  checked: boolean;
  reachable: boolean;
  onChoose: () => void;
  onDelete?: () => void;
}) {
  return (
    <span className="fd-look" data-checked={checked || undefined}>
      <button type="button" role="radio" aria-checked={checked} aria-label={name} tabIndex={reachable ? 0 : -1} title={hint} onClick={onChoose}><span>{name}</span></button>
      {onDelete && <button type="button" className="fd-look-delete" aria-label={`Delete ${name}`} title="Delete this look" onClick={onDelete}><Icon name="x" /></button>}
    </span>
  );
}

function SaveForm({ name, presets, onName, onSave, onCancel }: { name: string; presets: HighlightSettings["presets"]; onName: (name: string) => void; onSave: (name: string) => void; onCancel: () => void }) {
  const problemId = useId();
  const [tried, setTried] = useState(false);
  const problem = presetNameProblem(name);
  const replaces = presets.some((preset) => preset.name.toLowerCase() === name.trim().toLowerCase());
  const submit = (event: FormEvent) => {
    event.preventDefault();
    setTried(true);
    if (!problem) onSave(name.trim());
  };
  return (
    <form className="fd-save" data-unfinished onSubmit={submit} onKeyDown={(event) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      onCancel();
    }}>
      <input
        type="text"
        aria-label="Look name"
        placeholder="Name this look"
        maxLength={MAX_PRESET_NAME + 8}
        aria-invalid={(tried && !!problem) || undefined}
        aria-describedby={tried && problem ? problemId : undefined}
        value={name}
        autoFocus
        onChange={(event) => onName(event.target.value)}
      />
      <button type="submit" className="btn sm ink">{replaces ? "Replace" : "Save"}</button>
      <button type="button" className="btn sm ghost" onClick={onCancel}>Cancel</button>
      {tried && problem && <p id={problemId} className="msg warn" role="alert">{problem}</p>}
      {!problem && replaces && <p className="msg">Replaces your look of the same name.</p>}
    </form>
  );
}

export default function FocusLooks({ look, defaults, highlight, onLook, onHighlight }: {
  look: Look;
  defaults: FocusStyle;
  highlight: HighlightSettings;
  onLook: (look: Look) => void;
  onHighlight: (next: HighlightSettings) => Promise<boolean>;
}) {
  const toast = useToast();
  const group = useRef<HTMLDivElement>(null);
  const saveButton = useRef<HTMLButtonElement>(null);
  const focusNext = useRef<"save" | "checked" | { look: string } | null>(null);
  const [naming, setNaming] = useState(false);
  const [newName, setNewName] = useState("");
  const [tuned, setTuned] = useState<Look | null>(null);
  const [removed, setRemoved] = useState<{ preset: HighlightSettings["presets"][number]; index: number } | null>(null);
  const { presets } = highlight;
  const choice = currentChoice(look, defaults, presets);
  const deleted = removed && !presets.some(({ name }) => name.toLowerCase() === removed.preset.name.toLowerCase()) ? removed : null;
  const own = choice === null ? look : tuned && currentChoice(tuned, defaults, presets) === null ? tuned : null;

  useLayoutEffect(() => {
    const target = focusNext.current;
    if (target === null) return;
    const chips = [...(group.current?.querySelectorAll<HTMLElement>("[role=radio]") ?? [])];
    const element = target === "save" ? saveButton.current
      : chips.find((chip) => target === "checked" ? chip.getAttribute("aria-checked") === "true" : chip.getAttribute("aria-label") === target.look);
    if (!element) return;
    focusNext.current = null;
    element.focus();
  });

  const choose = (next: Look) => {
    if (choice === null) setTuned(look);
    setNaming(false);
    onLook(next);
  };
  const remove = (index: number) => {
    const preset = presets[index];
    focusNext.current = "checked";
    void onHighlight(deletePreset(highlight, preset.name));
    setRemoved({ preset, index });
  };
  const restore = ({ preset, index }: NonNullable<typeof removed>) => {
    focusNext.current = { look: preset.name };
    void onHighlight({ ...highlight, presets: [...presets.slice(0, index), preset, ...presets.slice(index)] });
  };

  return (
    <section className="fd-looks" aria-labelledby="focus-looks">
      <header>
        <h3 id="focus-looks">Looks</h3>
        {choice === null && !naming && <button ref={saveButton} type="button" className="link-btn" onClick={() => {
          setNewName("");
          setNaming(true);
        }}>Save look…</button>}
      </header>
      <div ref={group} className="fd-look-group" role="radiogroup" aria-labelledby="focus-looks" onKeyDown={moveRadio}>
        {PRESETS.map((preset) => {
          const checked = choice?.kind === "preset" && choice.id === preset.id;
          return <Chip key={preset.id} name={preset.name} hint={preset.hint} checked={checked} reachable={checked} onChoose={() => choose(presetLook(preset.id, defaults))} />;
        })}
        {presets.map((preset, index) => {
          const checked = choice?.kind === "saved" && choice.name === preset.name;
          return <Chip key={`saved:${preset.name}`} name={preset.name} hint="Your own look." checked={checked} reachable={checked}
            onChoose={() => choose(preset)} onDelete={() => remove(index)} />;
        })}
        {own && <Chip name={YOURS} hint={choice === null ? "Save these changes to keep them as a look." : "Your last changes, kept while you try looks."}
          checked={choice === null} reachable={choice === null} onChoose={() => choose(own)} />}
      </div>
      <div className="fd-deleted" data-empty={!deleted || undefined}>
        <span role="status">{deleted && `Deleted ${deleted.preset.name}.`}</span>
        {deleted && <button type="button" className="link-btn" aria-label={`Undo deleting ${deleted.preset.name}`} onClick={() => restore(deleted)}>Undo</button>}
      </div>
      {naming && choice === null && <SaveForm name={newName} presets={presets} onName={setNewName}
        onCancel={() => {
          focusNext.current = "save";
          setNaming(false);
        }}
        onSave={(name) => {
          void onHighlight(savePreset(highlight, name, look)).then((saved) => {
            if (!saved) return;
            focusNext.current = { look: name };
            setNaming(false);
            toast(`Saved ${name}`, "ok");
          });
        }} />}
    </section>
  );
}
