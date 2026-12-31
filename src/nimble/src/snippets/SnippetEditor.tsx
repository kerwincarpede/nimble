import { useRef, useState, type FormEvent, type ReactNode, type Ref } from "react";
import { ConfirmBlock, NameField } from "../app/forms";
import FileText from "../app/FileText";
import { Icon } from "../app/icons";
import { AppsField } from "./AppsField";
import type { SnippetDraft } from "./draft";
import { KeyCaps } from "./PasteKeys";
import type { FreedKey } from "./routes";
import { TextField, type TextFieldHandle } from "./TextField";

const MOST_KEYS = 2;

function FreedKeys({ keys }: { keys: FreedKey[] }) {
  const named = keys.slice(0, MOST_KEYS);
  const others = keys.length - named.length;
  return (
    <span className="snip-freed">This also frees {named.map((key, index) => (
      <span key={`${key.opens} ${key.keys.join(" ")}`}>{index > 0 && (others ? ", " : " and ")}<KeyCaps {...key} /></span>
    ))}{others > 0 && ` and ${others} more`}.</span>
  );
}

interface Props {
  id: string;
  draft: SnippetDraft;
  narrow: boolean;
  notice: ReactNode;
  keys: ReactNode;
  secrets: ReactNode;
  usedApps: string[];
  freed: FreedKey[];
  standing: "saved" | "removed" | "changed";
  savable: boolean;
  dirty: boolean;
  busy: boolean;
  asking: boolean;
  problems: { name: string | null; text: string | null; save: string | null };
  saveHint: string;
  nameRef: Ref<HTMLInputElement>;
  textRef: Ref<TextFieldHandle>;
  onEdit: (change: Partial<SnippetDraft>) => void;
  onSave: () => void;
  onBack: () => void;
  onReset: () => void;
  onDiscard: () => void;
  onKeep: () => void;
  onTakeFile: () => void;
  onDuplicate: () => void;
  onAskDelete: () => void;
  onDelete: () => void;
}

export function SnippetEditor({ id, draft, narrow, notice, keys, secrets, usedApps, freed, standing, savable, dirty, busy, asking, problems, saveHint, nameRef, textRef, ...on }: Props) {
  const [asked, setAsked] = useState<number | null>(null);
  const deleting = asked === draft.id;
  const backToDelete = useRef(false);
  const keepIt = () => {
    backToDelete.current = true;
    setAsked(null);
  };
  const existing = draft.previous !== null && standing !== "removed";
  return (
    <form className="snip-form" noValidate onSubmit={(event: FormEvent) => {
      event.preventDefault();
      on.onSave();
    }}>
      <div className="snip-body">
        {narrow && notice}
        {asking && (
          <ConfirmBlock confirmLabel="Discard changes" onConfirm={on.onDiscard} onKeep={on.onKeep}>
            {draft.previous === null ? "You haven't saved this snippet." : "This snippet has changes you haven't saved."}
          </ConfirmBlock>
        )}
        {standing === "removed" && <p className="notice warn" role="status"><Icon name="warn" /><span>This snippet was removed from the configuration file. Save to add it again.</span></p>}
        {standing === "changed" && (
          <div className="notice warn" role="status">
            <Icon name="warn" />
            <span>This snippet also changed in the configuration file. Save to keep your version.</span>
            <button type="button" className="btn sm" onClick={on.onTakeFile}>Use the file's version</button>
          </div>
        )}
        <div className="snip-title">
          {narrow && <button type="button" className="icon-btn" aria-label="Back to all snippets" title="Back to all snippets" onClick={on.onBack}><Icon name="back" /></button>}
          <NameField ref={nameRef} id={`${id}-name`} label="Name" labelHidden placeholder="Name this snippet" spellCheck={false} problem={problems.name} announce={!!problems.name}
            value={draft.name} onChange={(event) => on.onEdit({ name: event.target.value })} />
          {keys}
        </div>
        <TextField key={draft.id} ref={textRef} id={`${id}-text`} value={draft.text} problem={problems.text} onChange={(text) => on.onEdit({ text })} />
        <AppsField key={`apps-${draft.id}`} id={`${id}-apps`} apps={draft.apps} typing={draft.typing} used={usedApps} settled={draft.opened?.apps ?? []} onChange={on.onEdit} />
        {narrow && secrets}
      </div>
      <div className="snip-foot">
        {problems.save && <p className="msg bad" role="alert"><Icon name="warn" /><span><FileText text={problems.save} /></span></p>}
        {existing && deleting ? (
          <div className="snip-delete" role="group" aria-label="Delete this snippet" onKeyDown={(event) => {
            if (event.key !== "Escape") return;
            event.preventDefault();
            event.stopPropagation();
            keepIt();
          }}>
            <p id={`${id}-delete`}><b>Delete “{draft.previous}”?</b>{freed.length > 0 && <> <FreedKeys keys={freed} /></>}</p>
            <button type="button" className="btn danger" aria-disabled={busy} onClick={on.onDelete}>Delete</button>
            <button type="button" className="btn" autoFocus aria-describedby={`${id}-delete`} onClick={keepIt}>Keep</button>
          </div>
        ) : (
          <>
            <button type="submit" className="btn ink" title={saveHint} aria-disabled={!savable || busy}>Save</button>
            {(dirty || draft.previous === null) && <button type="button" className="btn" onClick={on.onReset}>{draft.previous === null ? "Cancel" : "Discard"}</button>}
            {existing && (
              <span className="snip-more">
                <button type="button" className="btn sm ghost" onClick={on.onDuplicate}><Icon name="copy" />Duplicate</button>
                <button type="button" className="btn sm ghost danger" ref={(node) => {
                  if (!node || !backToDelete.current) return;
                  backToDelete.current = false;
                  node.focus();
                }} onClick={() => {
                  setAsked(draft.id);
                  on.onAskDelete();
                }}><Icon name="trash" />Delete…</button>
              </span>
            )}
          </>
        )}
      </div>
    </form>
  );
}
