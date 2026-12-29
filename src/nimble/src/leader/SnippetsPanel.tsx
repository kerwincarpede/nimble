import { useEffect, useId, useRef, type Ref } from "react";
import MenuPath from "./MenuPath";
import { preview } from "./snippetFilter";
import type { SnippetsShown } from "./useSnippetSelector";

interface Props {
  panel: Ref<HTMLDivElement>;
  crumbs: string[];
  shown: SnippetsShown;
  captured: boolean;
  firing: string | null;
  skin: string;
  onBack: () => void;
  onPaste: (name: string) => void;
}

function emptyText({ total, error, filter }: SnippetsShown): string | null {
  if (error) return error;
  if (total === null) return null;
  if (!total) return "No snippets yet. Add one on the Snippets page in Nimble.";
  return filter.trim() ? "No snippet matches." : "No snippets for this app.";
}

export default function SnippetsPanel({ panel, crumbs, shown, captured, firing, skin, onBack, onPaste }: Props) {
  const ids = useId();
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const { groups, at, filter } = shown;
  const starts = groups.map((_, index) => groups.slice(0, index).reduce((count, { snippets }) => count + snippets.length, 0));
  const any = groups.length > 0;

  useEffect(() => {
    if (!captured) input.current?.focus();
  }, [captured]);

  useEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView?.({ block: "nearest" });
  }, [at, filter]);

  return (
    <div ref={panel} className="ov-panel ov-snippets" onMouseDown={(event) => { if (event.target !== input.current) event.preventDefault(); }}>
      {skin === "halo" && <div className="ov-rim" aria-hidden="true" />}
      <MenuPath crumbs={crumbs} onBack={onBack} />
      <input
        ref={input}
        className="ov-find"
        type="text"
        role="combobox"
        aria-label="Find a snippet"
        aria-expanded={any}
        aria-controls={`${ids}-list`}
        aria-activedescendant={any ? `${ids}-${at}` : undefined}
        aria-autocomplete="list"
        autoComplete="off"
        spellCheck={false}
        placeholder="Find a snippet"
        readOnly={captured}
        value={filter}
        onChange={(event) => shown.setFilter(event.target.value)}
      />
      <div ref={list} id={`${ids}-list`} className="ov-found" role="listbox" aria-label="Snippets">
        {groups.map(({ title, snippets }, group) => (
          <div key={title} role="group" aria-labelledby={`${ids}-group-${group}`}>
            <div id={`${ids}-group-${group}`} className="ov-group">{title}</div>
            {snippets.map(({ name, text }, index) => {
              const place = starts[group] + index;
              return (
                <button
                  key={name}
                  id={`${ids}-${place}`}
                  type="button"
                  role="option"
                  tabIndex={-1}
                  aria-label={name}
                  aria-description={preview(text)}
                  aria-selected={place === at}
                  className={`ov-snippet${place === at ? " on" : ""}${firing === name ? " pressed" : ""}`}
                  onClick={() => onPaste(name)}
                >
                  <b>{name}</b>
                  <small>{preview(text)}</small>
                </button>
              );
            })}
          </div>
        ))}
      </div>
      <div role="status" className="ov-none">{any ? null : emptyText(shown)}</div>
    </div>
  );
}
