import type { FormEvent, ReactNode, Ref } from "react";
import { ConfirmBlock, InlineConfirm, NameField } from "../app/forms";
import FileText from "../app/FileText";
import { Icon } from "../app/icons";
import { AppsField } from "./AppsField";
import type { SnippetDraft } from "./draft";
import { TextField, type TextFieldHandle } from "./TextField";

interface Props {
  id: string;
  draft: SnippetDraft;
  narrow: boolean;
  notice: ReactNode;
  keys: ReactNode;
  secrets: ReactNode;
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
  onDelete: () => void;
}

export function SnippetEditor({ id, draft, narrow, notice, keys, secrets, standing, savable, dirty, busy, asking, problems, saveHint, nameRef, textRef, ...on }: Props) {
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
        <AppsField key={`apps-${draft.id}`} id={`${id}-apps`} apps={draft.apps} typing={draft.typing} onChange={on.onEdit} />
        {narrow && secrets}
      </div>
      <div className="snip-foot">
        {problems.save && <p className="msg bad" role="alert"><Icon name="warn" /><span><FileText text={problems.save} /></span></p>}
        <button type="submit" className="btn ink" title={saveHint} aria-disabled={!savable || busy}>Save</button>
        {(dirty || draft.previous === null) && <button type="button" className="btn" onClick={on.onReset}>{draft.previous === null ? "Cancel" : "Discard"}</button>}
        {existing && (
          <span className="snip-more">
            <button type="button" className="btn sm ghost" onClick={on.onDuplicate}><Icon name="copy" />Duplicate</button>
            <InlineConfirm key={draft.id} action="Delete…" confirmLabel="Delete" escapeKeeps onConfirm={on.onDelete} />
          </span>
        )}
      </div>
    </form>
  );
}
