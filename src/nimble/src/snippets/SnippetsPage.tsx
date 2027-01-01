import { useCallback, useEffect, useId, useMemo, useRef, useState, type Dispatch, type KeyboardEvent as ReactKeyboardEvent, type SetStateAction } from "react";
import Dropdown from "../app/Dropdown";
import FileText from "../app/FileText";
import { Icon } from "../app/icons";
import { useHost } from "../app/platform";
import { useToast } from "../app/toast";
import { useNarrowerThan } from "../app/useNarrowerThan";
import type { LeaderFocus } from "../leader/LeaderPage";
import { shortcutKey } from "../leader/menuKeys";
import { matching } from "../leader/snippetFilter";
import { remember, remembered } from "../leader/storage";
import { useLeaders } from "../leader/useLeaders";
import { liveWorkspaces } from "../live-workspaces/api";
import { workspaceLayer } from "../live-workspaces/keyBindings";
import type { WorkspaceLayer } from "../live-workspaces/tiling";
import { useConfigReload, useLatestReply } from "../runtime/usePageEvent";
import { snippets as request, type SavedSnippets, type Snippet } from "./api";
import { blank, copyName, draftOf, edited, markers, nameProblem, newDraft, reconciled, sameSnippet, snippetOf, textProblem, withApps, type SnippetDraft } from "./draft";
import { inOrder, type SnippetOrder } from "./order";
import { GiveKeyButton, PasteRouteButton, RouteCaps } from "./PasteKeys";
import { dated } from "./placeholders";
import { keysFreedBy, routeToSnippet, routeToSnippets, type PasteRoute } from "./routes";
import { SnippetEditor } from "./SnippetEditor";
import { SnippetList, type SnippetListHandle } from "./SnippetList";
import type { TextFieldHandle } from "./TextField";
import { Welcome } from "./Welcome";
import "./snippets.css";

const NARROW = 721;
const ORDER = "nimble.snippets.order";
const ORDERS = [{ value: "recent", label: "Recently used" }, { value: "name", label: "Name" }];

export type SnippetDraftState = [SnippetDraft | null, Dispatch<SetStateAction<SnippetDraft | null>>];

interface Props {
  draftState: SnippetDraftState;
  onShowLeader: (focus: LeaderFocus) => void;
  asked?: string | null;
  onAsked?: () => void;
}

function filledIn(snippet: Snippet): Snippet {
  const text = dated(snippet.text);
  return text === snippet.text ? snippet : { ...snippet, text };
}

interface Next {
  draft: SnippetDraft | null;
  focus?: () => void;
}

export default function SnippetsPage({ draftState, onShowLeader, asked = null, onAsked }: Props) {
  const [draft, setDraft] = draftState;
  const [saved, setSaved] = useState<Snippet[] | null>(null);
  const [recent, setRecent] = useState<string[]>([]);
  const [order, setOrder] = useState<SnippetOrder>(() => remembered(ORDER) === "name" ? "name" : "recent");
  const [shortcuts, setShortcuts] = useState<WorkspaceLayer | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [recoveredFrom, setRecoveredFrom] = useState<string | null>(null);
  const [saveProblem, setSaveProblem] = useState<string | null>(null);
  const [tried, setTried] = useState(false);
  const [search, setSearch] = useState("");
  const [busy, setBusy] = useState(false);
  const [next, setNext] = useState<Next | null>(null);
  const list = useRef<SnippetListHandle>(null);
  const searchField = useRef<HTMLInputElement>(null);
  const newButton = useRef<HTMLButtonElement>(null);
  const editor = useRef<HTMLElement>(null);
  const nameField = useRef<HTMLInputElement>(null);
  const textField = useRef<TextFieldHandle>(null);
  const afterRender = useRef<(() => void) | null>(null);
  const latest = useRef({ draft, saved, busy, search });
  const mounted = useRef(true);
  const arrived = useRef(false);
  const replies = useLatestReply();
  const toast = useToast();
  const narrow = useNarrowerThan(NARROW);
  const { platform } = useHost();
  const { saved: leaders, status } = useLeaders();
  const id = useId();

  useEffect(() => {
    latest.current = { draft, saved, busy, search };
    const run = afterRender.current;
    afterRender.current = null;
    run?.();
  });
  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; };
  }, []);

  const receive = useCallback((answer: SavedSnippets) => {
    setSaved(answer.snippets);
    setRecent(answer.recent ?? []);
    setRecoveredFrom(answer.recoveredFrom ?? null);
    setFailure(null);
  }, []);

  const load = useCallback(() => {
    const current = replies.ask();
    request({ kind: "load" }).then((answer) => {
      if (!current()) return;
      receive(answer);
      const open = latest.current.draft;
      const kept = open && reconciled(open, answer.snippets);
      if (kept !== open) setDraft(kept);
    }, (error: unknown) => { if (current()) setFailure(String(error)); });
  }, [receive, replies, setDraft]);
  useEffect(load, [load]);
  useConfigReload(load);

  const show = useCallback((wanted: SnippetDraft | null, focus: () => void) => {
    setDraft(wanted);
    setNext(null);
    setTried(false);
    setSaveProblem(null);
    afterRender.current = focus;
  }, [setDraft]);

  const settle = useCallback((wanted: SnippetDraft | null, from: string | null) => {
    if (!wanted) {
      if (from === null || !list.current?.focus(from)) (searchField.current ?? newButton.current)?.focus({ preventScroll: true });
    } else if (wanted.previous === null) {
      const copied = latest.current.saved?.some(({ text }) => text === wanted.text);
      if (!wanted.name || copied) {
        nameField.current?.focus();
        nameField.current?.select();
      }
      else if (markers(wanted.text)) textField.current?.focus();
      else textField.current?.selectAll();
    } else if (!list.current?.focus(wanted.previous)) editor.current?.focus({ preventScroll: true });
  }, []);

  const go = useCallback((wanted: SnippetDraft | null, focus?: () => void) => {
    const { draft: open, busy: waiting, saved: known } = latest.current;
    if (waiting) return;
    const unsaved = !!open && (edited(open) || (open.previous !== null && !known?.some(({ name }) => name === open.previous)));
    if (unsaved) return setNext({ draft: wanted, focus });
    show(wanted, focus ?? (() => settle(wanted, open?.previous ?? null)));
  }, [settle, show]);

  const openRow = useCallback((name: string) => {
    const snippet = latest.current.saved?.find((other) => other.name === name);
    if (snippet && latest.current.draft?.previous !== name) go(draftOf(snippet));
  }, [go]);
  const toSearch = useCallback(() => {
    searchField.current?.focus();
    searchField.current?.select();
  }, []);
  const findSnippet = useCallback(() => {
    if (searchField.current || !latest.current.saved?.length) toSearch();
    else go(null, toSearch);
  }, [go, toSearch]);
  const ordered = useMemo(() => inOrder(saved ?? [], order, recent), [order, recent, saved]);
  const listed = useMemo(() => ordered.map(filledIn), [ordered]);
  const dynamic = useMemo(() => ordered.filter((snippet, place) => snippet !== listed[place]), [listed, ordered]);
  const found = useMemo(() => {
    const first = matching(listed, search);
    if (!search.trim()) return first;
    const names = new Set(first.map(({ name }) => name));
    return [...first, ...matching(dynamic, search).filter(({ name }) => !names.has(name))];
  }, [dynamic, listed, search]);
  const usedApps = useMemo(() => {
    const times = new Map<string, number>();
    for (const app of (saved ?? []).flatMap(({ apps }) => apps)) times.set(app, (times.get(app) ?? 0) + 1);
    return withApps([], [...times].sort(([, one], [, other]) => other - one).map(([app]) => app));
  }, [saved]);

  useEffect(() => {
    if (!saved || arrived.current) return;
    arrived.current = true;
    const at = document.activeElement;
    const free = !at || at === document.body || !!at.closest("header nav");
    if (free && !document.querySelector('[role="dialog"]')) searchField.current?.focus({ preventScroll: true });
  }, [saved]);
  useEffect(() => {
    if (asked === null || !saved || busy) return;
    onAsked?.();
    go(newDraft({ name: asked.trim(), text: "", apps: [] }));
  }, [asked, busy, go, onAsked, saved]);

  const theirs = draft?.previous == null ? undefined : saved?.find(({ name }) => name === draft.previous);
  const removed = !!saved && !busy && !!draft && draft.previous !== null && !theirs;
  const dirty = !!draft && (removed || (theirs ? !sameSnippet(snippetOf(draft), snippetOf(draftOf(theirs))) : edited(draft)));
  const changedInFile = dirty && !busy && !!theirs && !!draft?.opened && !sameSnippet(theirs, draft.opened);
  const savable = !!draft && (draft.previous === null ? !blank(draft) : dirty);

  const save = async () => {
    if (!draft || !saved || busy || !savable) return;
    const name = nameProblem(draft, removed ? [] : saved);
    const text = textProblem(draft);
    setTried(true);
    if (name || text || markers(draft.text) > 1) {
      if (name) nameField.current?.focus();
      else textField.current?.focus();
      return;
    }
    const snippet = snippetOf(draft);
    setBusy(true);
    setSaveProblem(null);
    try {
      const answer = await request({ kind: "save", previous: removed ? null : draft.previous, snippet });
      replies.settle();
      receive(answer);
      const kept = answer.snippets.find((other) => other.name === snippet.name) ?? snippet;
      const open = latest.current.draft;
      if (open?.id === draft.id) {
        setDraft(sameSnippet(snippetOf(open), snippet) ? { ...draftOf(kept), id: open.id } : { ...open, previous: kept.name, opened: kept });
        setTried(false);
      }
      if (!matching([kept, filledIn(kept)], latest.current.search).length) setSearch("");
      setNext(null);
      toast("Snippet saved");
    } catch (error) {
      setSaveProblem(String(error));
    } finally {
      setBusy(false);
    }
  };

  const restore = async (undo: unknown, reopened: SnippetDraft) => {
    try {
      const answer = await request({ kind: "restore", undo });
      replies.settle();
      if (!mounted.current) {
        setDraft((open) => open ?? reopened);
        return;
      }
      receive(answer);
      if (!latest.current.draft) show(reopened, () => settle(reopened, null));
    } catch (error) {
      toast(`Couldn't bring the snippet back: ${String(error)}`, "warn");
    }
  };

  const askDelete = () => {
    liveWorkspaces({ kind: "load" }).then(({ tiling }) => setShortcuts(workspaceLayer(tiling)), () => {});
  };

  const remove = async () => {
    if (!theirs || !draft || busy) return;
    const at = found.findIndex(({ name }) => name === theirs.name);
    const beside = found[at + 1] ?? found[at - 1];
    setBusy(true);
    try {
      const answer = await request({ kind: "delete", name: theirs.name });
      replies.settle();
      receive(answer);
      show(null, () => settle(null, beside?.name ?? null));
      toast("Snippet deleted", "ok", answer.undo == null ? undefined : { label: "Undo", run: () => void restore(answer.undo, draft) });
    } catch (error) {
      setSaveProblem(String(error));
    } finally {
      setBusy(false);
    }
  };

  const reset = () => {
    if (busy) return;
    if (theirs) show({ ...draftOf(theirs) }, () => settle(draftOf(theirs), null));
    else if (removed) show(null, () => settle(null, null));
    else go(null);
  };

  const keys = useRef<Record<string, () => void>>({});
  useEffect(() => {
    const keep = () => void save();
    keys.current = { s: keep, enter: keep, f: findSnippet, n: () => { if (saved) go(draftOf()); } };
  });
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.isComposing || event.altKey || document.querySelector('[role="dialog"]')) return;
      const bare = !event.metaKey && !event.ctrlKey;
      const modifier = !event.shiftKey && (platform === "macos" ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey);
      const writing = event.target instanceof Element && !!event.target.closest("input, textarea, [role=listbox], [role=menu]");
      const run = bare && event.key === "/" && !writing ? findSnippet : modifier ? keys.current[shortcutKey(event)] : undefined;
      if (!run) return;
      event.preventDefault();
      if (!event.repeat) run();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [findSnippet, platform]);

  if (!saved && !failure) return <p className="snip-loading" role="status">Loading snippets…</p>;

  const openRoute = (route: PasteRoute) => onShowLeader({ leaderId: route.leader.id, keys: route.keys });
  const route = leaders && routeToSnippets(leaders.leaders, status);
  const own = leaders && draft?.previous != null ? routeToSnippet(leaders.leaders, status, draft.previous) : null;
  const notice = recoveredFrom ? <p className="notice warn file-notice" role="status"><Icon name="warn" /><span>Opened the last good copy of your configuration. <FileText text={recoveredFrom} /></span></p>
    : saved && failure ? <p className="notice warn file-notice" role="status"><Icon name="warn" /><span>Couldn't read your snippets again. <FileText text={failure} /></span></p>
      : null;
  const secrets = <p className="snip-secrets"><Icon name="shield" /><span>Plain text. Don't store passwords here.</span></p>;
  const count = saved?.length ?? 0;
  const searching = search.trim() !== "";
  const press = (key: string) => platform === "macos" ? `⌘ ${key}` : `Ctrl+${key}`;
  const showList = !narrow || !draft;
  const stacked = narrow && !draft && !count;

  const onSearchKey = (event: ReactKeyboardEvent<HTMLInputElement>) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "ArrowDown" && found.length) {
      event.preventDefault();
      list.current?.focus(found[0].name);
    } else if (event.key === "Enter" && !event.metaKey && !event.ctrlKey && found.length) {
      event.preventDefault();
      if (draft?.previous === found[0].name) list.current?.focus(draft.previous);
      else openRow(found[0].name);
    } else if (event.key === "Escape" && search) {
      event.preventDefault();
      setSearch("");
    }
  };

  return (
    <div className={`snip-page${narrow ? " narrow" : ""}`}>
      {showList && (
        <aside className="list-pane snip-list" aria-label="Snippets">
          <div className="lp-head">
            <h1>Snippets</h1>
            <button ref={newButton} type="button" className="btn ink sm" title={`New snippet (${press("N")})`} disabled={!saved} onClick={() => go(draftOf())}><Icon name="plus" />New</button>
          </div>
          {route ? <div className="snip-how"><PasteRouteButton route={route} onOpen={() => openRoute(route)} /></div> : <p className="lp-sub">Saved text to paste into any app</p>}
          {leaders && !route && saved && (
            <div className="snip-link">
              <p>No key opens your snippets yet.</p>
              <button type="button" className="btn sm" onClick={() => onShowLeader({ add: { kind: "snippets" } })}><Icon name="key" />Add to leader menu</button>
            </div>
          )}
          {notice}
          {count > 0 && (
            <div className="snip-search">
              <Icon name="search" />
              <input ref={searchField} type="search" aria-label="Search snippets" title={`Search (${press("F")})`} placeholder="Search" autoComplete="off" spellCheck={false} value={search} onKeyDown={onSearchKey} onChange={(event) => setSearch(event.target.value)} />
              {search && <button type="button" tabIndex={-1} aria-label="Clear search" title="Clear" onClick={() => {
                setSearch("");
                toSearch();
              }}><Icon name="x" /></button>}
            </div>
          )}
          {count > 1 && (
            <div className={`snip-sort${found.length ? "" : " none"}`}>
              <small role="status">{searching ? (found.length ? `${found.length} of ${count}` : "No snippet matches.") : `${count} snippets`}</small>
              {!searching && <Dropdown className="snip-order" label="Order" value={order} options={ORDERS} onChange={(next) => {
                remember(ORDER, next);
                setOrder(next as SnippetOrder);
              }} />}
            </div>
          )}
          <SnippetList ref={list} snippets={found} filter={search} current={draft?.previous ?? null} onOpen={openRow} onLeaveUp={toSearch} />
          {!stacked && secrets}
        </aside>
      )}
      {(!narrow || draft || stacked) && (
        <section ref={editor} tabIndex={-1} className="snip-edit" aria-label={draft ? (draft.previous !== null ? `Edit ${draft.previous}` : "New snippet") : "Snippet"}>
          {draft && saved ? (
            <SnippetEditor id={id} draft={draft} narrow={narrow} notice={notice} secrets={secrets} usedApps={usedApps} freed={theirs && leaders ? keysFreedBy(theirs.name, leaders.leaders, shortcuts) : []}
              keys={theirs && leaders && (own ? <PasteRouteButton route={own} onOpen={() => openRoute(own)} /> : <GiveKeyButton onGive={() => onShowLeader({ add: { kind: "snippet", snippet: theirs.name } })} />)}
              standing={removed ? "removed" : changedInFile ? "changed" : "saved"} savable={savable} dirty={dirty} busy={busy} asking={!!next}
              problems={{ name: tried ? nameProblem(draft, removed ? [] : saved) : null, text: tried ? textProblem(draft) : null, save: saveProblem }}
              saveHint={`Save (${press("S")})`} nameRef={nameField} textRef={textField}
              onEdit={(change) => {
                if (latest.current.draft?.id === draft.id) setDraft({ ...draft, ...change });
                setSaveProblem(null);
              }}
              onSave={() => void save()} onBack={() => go(null)} onReset={reset}
              onDiscard={() => { if (next && !busy) show(next.draft, next.focus ?? (() => settle(next.draft, draft.previous))); }}
              onKeep={() => {
                setNext(null);
                afterRender.current = () => { if (document.activeElement === document.body) textField.current?.focus(); };
              }}
              onTakeFile={() => { if (theirs) show(draftOf(theirs), () => textField.current?.focus()); }}
              onDuplicate={() => { if (theirs) go(newDraft({ ...theirs, name: copyName(theirs.name, saved) })); }}
              onAskDelete={askDelete} onDelete={() => void remove()} />
          ) : failure && !saved ? (
            <div className="snip-rest" role="alert">
              <span className="snip-rest-icon warn"><Icon name="warn" /></span>
              <b>Nimble can't read your snippets</b>
              <p><FileText text={failure} /></p>
              <button type="button" className="btn" onClick={load}>Try again</button>
            </div>
          ) : count ? (
            <div className="snip-rest">
              <span className="snip-rest-icon"><Icon name="paste" /></span>
              <b>Choose a snippet to edit</b>
              {route && <p>To paste one, press <RouteCaps route={route} /> and type part of its name.</p>}
            </div>
          ) : (
            <Welcome onStart={(snippet) => go(newDraft(snippet))} />
          )}
        </section>
      )}
      {stacked && secrets}
    </div>
  );
}
