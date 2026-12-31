import { useLayoutEffect, useRef, useState } from "react";
import { Icon } from "../app/icons";
import FileText from "../app/FileText";
import { dated, unmarked } from "../snippets/placeholders";
import { useChoosing } from "./choosing";
import Marked from "./Marked";
import { useOpenSnippets } from "./openSnippets";
import SnippetChooser from "./SnippetChooser";
import { useSavedSnippets } from "./useSavedSnippets";

export default function SnippetField({ value, autoFocus = false, onChange }: { value: string; autoFocus?: boolean; onChange: (name: string) => void }) {
  const { saved, error } = useSavedSnippets();
  const openSnippets = useOpenSnippets();
  const [asked, setAsked] = useState(autoFocus);
  const [left, setLeft] = useState(!autoFocus);
  const [open, setOpen] = useState(!value);
  const button = useRef<HTMLButtonElement>(null);
  const chooser = useRef<HTMLDivElement>(null);
  const chosen = saved?.find(({ name }) => name === value);
  const removed = !!value && !!saved && !chosen;
  const choosing = open && !!saved?.length;
  useChoosing(!value && open && !left);

  const scrolled = useRef<{ pane: Element; top: number } | null>(null);
  useLayoutEffect(() => {
    if (!asked) return;
    if (choosing) {
      const pane = chooser.current?.closest(".lc-insp");
      if (pane) scrolled.current = { pane, top: pane.scrollTop };
      chooser.current?.scrollIntoView?.({ block: "nearest" });
      return;
    }
    if (!button.current) return;
    button.current.focus({ preventScroll: true });
    if (scrolled.current) scrolled.current.pane.scrollTop = scrolled.current.top;
  }, [asked, choosing]);

  const close = () => {
    setAsked(true);
    setOpen(false);
  };
  const reopen = () => {
    setAsked(true);
    setLeft(false);
    setOpen(true);
  };

  return (
    <div className="field cut-snippet-field">
      <span className="label">Snippet</span>
      {removed && <div className="chip-note warn" role="status"><Icon name="warn" /><span>There is no snippet named “{value}”, so this key pastes nothing. {saved.length ? "Choose another one." : "Save one on the Snippets page, then choose it here."}</span></div>}
      {value && !removed && !open && (
        <div className="cut-snippet">
          <b>{value}</b>
          <button ref={button} type="button" className="btn sm" aria-label="Change snippet" onClick={reopen}>Change</button>
          {chosen && <p><Marked text={shown(chosen.text)} tags /></p>}
        </div>
      )}
      {error && <p className="msg bad" role="alert"><Icon name="warn" /><span><FileText text={error} /></span></p>}
      {choosing && (
        <div ref={chooser}>
          <SnippetChooser saved={saved} value={chosen?.name ?? ""} autoFocus={asked} onLeave={() => setLeft(true)} onReturn={() => setLeft(false)} onCancel={close} onChoose={(name) => {
            if (name !== value) onChange(name);
            close();
          }} />
        </div>
      )}
      {!open && !!saved?.length && (!value || removed) && <button ref={button} type="button" className="dropdown" onClick={reopen}><span className="placeholder">Choose a snippet</span><Icon name="down" /></button>}
      {saved && !saved.length && (
        <div className="cut-snippet-none">
          <b>No snippets yet</b>
          {!removed && <span>Save text on the Snippets page, then choose it here.</span>}
          {openSnippets && <button type="button" className="btn sm" onClick={openSnippets}>Open Snippets</button>}
        </div>
      )}
      {value && !removed && !open && <small>Pastes this text into the app in front.</small>}
    </div>
  );
}

const shown = (text: string) => dated(unmarked(text.replace(/[ \t]*\{cursor\}(?=[,.;:!?)\]])/g, ""))).trim();
