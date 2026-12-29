import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { ConfirmBlock, InlineConfirm, NameField } from "../app/forms";
import { Icon } from "../app/icons";
import { useToast } from "../app/toast";
import { preview } from "../leader/snippetFilter";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import { snippets as request, type Snippet, type SnippetRequest } from "./api";
import { changed, draftOf, MARKER, searched, snippetOf, unmarked, withMarker, type SnippetDraft } from "./draft";
import "./snippets.css";

export type SnippetDraftState = [SnippetDraft | null, (draft: SnippetDraft | null) => void];

export default function SnippetsPage({ draftState }: { draftState: SnippetDraftState }) {
  const [draft, setDraft] = draftState;
  const [saved, setSaved] = useState<Snippet[] | null>(null);
  const [loaded, setLoaded] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [busy, setBusy] = useState(false);
  const [next, setNext] = useState<SnippetDraft | null>(null);
  const textField = useRef<HTMLTextAreaElement>(null);
  const wasRemoved = useRef(false);
  const caret = useRef<number | null>(null);
  const toast = useToast();
  const ids = useId();

  const load = useCallback(() => {
    request({ kind: "load" }).then(({ snippets }) => {
      setSaved(snippets);
      setLoaded(true);
      setProblem(null);
    }, (error: unknown) => {
      setSaved((current) => current ?? []);
      setProblem(String(error));
    });
  }, []);

  useEffect(() => {
    load();
    const stop = listen(CONFIG_CHANGED_EVENT, load);
    return () => void stop.then((unlisten) => unlisten()).catch(() => {});
  }, [load]);

  useEffect(() => {
    if (caret.current === null) return;
    textField.current?.focus();
    textField.current?.setSelectionRange(caret.current, caret.current);
    caret.current = null;
  });

  const edited = !!draft && changed(draft, saved ?? []);
  const removed = loaded && !busy && !!draft && draft.previous !== null && !saved?.some(({ name }) => name === draft.previous);
  useLayoutEffect(() => {
    if (removed && !wasRemoved.current && !edited) setDraft(null);
    wasRemoved.current = removed;
  }, [removed, edited, setDraft]);

  if (!saved) return <p className="snip-loading" role="status">Loading snippets…</p>;

  const dirty = edited || removed;
  const edit = (change: Partial<SnippetDraft>) => {
    if (draft) setDraft({ ...draft, ...change });
  };
  const open = (wanted: SnippetDraft) => {
    if (dirty) return setNext(wanted);
    setProblem(null);
    setDraft(wanted);
  };
  const send = async (change: SnippetRequest, after: (saved: Snippet[]) => SnippetDraft | null, done: string) => {
    if (busy) return;
    setBusy(true);
    try {
      const { snippets } = await request(change);
      setSaved(snippets);
      setDraft(after(snippets));
      setNext(null);
      setProblem(null);
      toast(done);
    } catch (error) {
      setProblem(String(error));
    } finally {
      setBusy(false);
    }
  };
  const save = () => {
    if (!draft || !dirty) return;
    const snippet = snippetOf(draft);
    if (!snippet.name) return setProblem("Give the snippet a name.");
    if (!unmarked(snippet.text).trim()) return setProblem("Give the snippet some text.");
    void send({ kind: "save", previous: removed ? null : draft.previous, snippet }, (now) => draftOf(now.find(({ name }) => name === snippet.name) ?? snippet), "Snippet saved");
  };
  const insertCursor = () => {
    const field = textField.current;
    if (!field || !draft) return;
    const placed = withMarker(draft.text, field.selectionStart, field.selectionEnd);
    caret.current = placed.caret;
    edit({ text: placed.text });
  };
  const found = searched(saved, search);

  return (
    <div className="snip-page">
      <aside className="list-pane snip-list" aria-label="Snippets">
        <div className="lp-head">
          <h1>Snippets</h1>
          <button type="button" className="btn ink sm" title="New snippet" onClick={() => open(draftOf())}><Icon name="plus" />New</button>
        </div>
        <p className="lp-sub">Saved text to paste into any app</p>
        {saved.length > 0 && <input type="search" className="snip-search" aria-label="Search snippets" placeholder="Search" value={search} onChange={(event) => setSearch(event.target.value)} />}
        <ul className="wsl" aria-label="Snippet list">
          {found.map((snippet) => {
            const current = draft?.previous === snippet.name;
            return (
              <li key={snippet.name}>
                <button type="button" className={`wsr snip-row${current ? " sel" : ""}`} aria-current={current} aria-label={snippet.name} aria-description={snippet.apps.join(", ") || "Everywhere"} onClick={() => { if (!current) open(draftOf(snippet)); }}>
                  <span className="wsr-txt">
                    <b>{snippet.name}</b>
                    <small>{preview(unmarked(snippet.text))}</small>
                  </span>
                  {snippet.apps.length > 0 && <span className="snip-apps">{snippet.apps.join(", ")}</span>}
                </button>
              </li>
            );
          })}
        </ul>
        {saved.length > 0 && !found.length && <p className="lp-sub" role="status">No snippet matches.</p>}
        <div className="lp-foot"><p>Don't store passwords or other secrets here. Snippets are saved as plain text in <code>settings.toml</code>.</p></div>
      </aside>
      <section className="snip-edit" aria-label={draft ? (draft.previous ? `Edit ${draft.previous}` : "New snippet") : "Snippet"}>
        {draft ? (
          <form onSubmit={(event) => { event.preventDefault(); save(); }}>
            <h2>{draft.previous ?? "New snippet"}</h2>
            {next && (
              <ConfirmBlock confirmLabel="Discard changes" onConfirm={() => { setDraft(next); setNext(null); setProblem(null); }} onKeep={() => setNext(null)}>
                This snippet has changes you haven't saved.
              </ConfirmBlock>
            )}
            {removed && <p className="msg warn" role="status"><Icon name="warn" />This snippet was removed from the configuration file. Save to add it again.</p>}
            <NameField key={draft.previous ?? ""} id={`${ids}-name`} label="Name" problem={null} value={draft.name} autoFocus={draft.previous === null} onChange={(event) => edit({ name: event.target.value })} />
            <div className="field">
              <div className="snip-text-head">
                <label className="label" htmlFor={`${ids}-text`}>Text</label>
                <button type="button" className="btn sm" onClick={insertCursor}>Insert cursor</button>
              </div>
              <textarea ref={textField} id={`${ids}-text`} rows={10} spellCheck={false} value={draft.text} aria-describedby={`${ids}-text-help`} onChange={(event) => edit({ text: event.target.value })} />
              <small id={`${ids}-text-help`}><code>{MARKER}</code> marks where the cursor goes after pasting.</small>
            </div>
            <div className="field">
              <label htmlFor={`${ids}-apps`}>Works in</label>
              <input id={`${ids}-apps`} type="text" autoComplete="off" placeholder="Everywhere" value={draft.apps} aria-describedby={`${ids}-apps-help`} onChange={(event) => edit({ apps: event.target.value })} />
              <small id={`${ids}-apps-help`}>App names, separated by commas. Leave it empty to use the snippet everywhere.</small>
            </div>
            {problem && <p className="msg bad" role="alert"><Icon name="warn" />{problem}</p>}
            <div className="snip-foot">
              <button type="submit" className="btn ink" disabled={!dirty || busy}>Save</button>
              {(dirty || !draft.previous) && <button type="button" className="btn" onClick={() => { setProblem(null); setDraft(draft.previous && !removed ? draftOf(saved.find(({ name }) => name === draft.previous)) : null); }}>{draft.previous ? "Discard" : "Cancel"}</button>}
              {draft.previous && !removed && <InlineConfirm key={draft.previous} action="Delete…" confirmLabel="Delete" onConfirm={() => { if (draft.previous) void send({ kind: "delete", name: draft.previous }, () => null, "Snippet deleted"); }} />}
            </div>
          </form>
        ) : (
          <div className="insp-ph">
            <Icon name="paste" />
            <b>{saved.length ? "Choose a snippet to edit" : "No snippets yet"}</b>
            <span>Save text you type often. Add Snippets to a leader menu to find and paste it.</span>
            {problem && <p className="msg bad" role="alert"><Icon name="warn" />{problem}</p>}
          </div>
        )}
      </section>
    </div>
  );
}
