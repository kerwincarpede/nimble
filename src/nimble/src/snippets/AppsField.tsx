import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent } from "react";
import { createPortal } from "react-dom";
import { Icon } from "../app/icons";
import { AppTile } from "../runtime/TargetFields";
import type { InstalledApp } from "../workspace/api";
import { appMatches, installedApps } from "../workspace/apps";
import { sameApp, withApps } from "./draft";

const MOST_MATCHES = 6;
const TALLEST = 250;
const EDGE = 8;
const GAP = 4;

interface Props {
  id: string;
  apps: string[];
  typing: string;
  used: string[];
  settled: string[];
  onChange: (change: { apps: string[]; typing: string }) => void;
}

interface Option {
  name: string;
  app?: InstalledApp["app"];
  typed?: boolean;
}

const startsWith = (name: string, typed: string) => name.toLowerCase().startsWith(typed.toLowerCase());
const isCalled = ({ name, fileName = "", otherNames = [], app }: InstalledApp, wanted: string) => [name, fileName, ...otherNames, ...Object.values(app)].some((known) => sameApp(String(known), wanted));
const byName = (one: InstalledApp, other: InstalledApp) => one.name.localeCompare(other.name);

function optionsFor(typed: string, apps: string[], used: string[], installed: InstalledApp[]): Option[] {
  const free = (name: string) => withApps(apps, [name]) !== apps;
  const names = [...new Map(installed.map((app) => [app.name.toLowerCase(), app])).values()].filter(({ name }) => free(name));
  const known = used.filter(free).map((name) => ({ name, app: names.find((app) => sameApp(app.name, name))?.app }));
  const others = names.filter(({ name }) => !known.some((option) => sameApp(option.name, name)));
  if (!typed) return [...known, ...others.sort(byName)];
  const found = [...known.filter(({ name }) => name.toLowerCase().includes(typed.toLowerCase())), ...others.filter((app) => appMatches(app, typed))]
    .sort((one, other) => Number(startsWith(other.name, typed)) - Number(startsWith(one.name, typed)))
    .slice(0, MOST_MATCHES);
  if (!found.length || found.some(({ name }) => sameApp(name, typed))) return found;
  return [...found, { name: typed, typed: true }];
}

export function AppsField({ id, apps, typing, used, settled, onChange }: Props) {
  const field = useRef<HTMLInputElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const quiet = useRef(false);
  const [installed, setInstalled] = useState<InstalledApp[]>([]);
  const [focused, setFocused] = useState(false);
  const [open, setOpen] = useState(false);
  const [cursor, setCursor] = useState<number | null>(null);
  const [place, setPlace] = useState<CSSProperties>({});

  const typed = typing.trim();
  const options = open ? optionsFor(typed, apps, used, installed) : [];
  const shown = options.length > 0;
  const guess = !typed ? -1 : startsWith(options[0]?.name ?? "", typed) ? 0 : options.length - 1;
  const chosen = shown ? Math.min(cursor ?? guess, options.length - 1) : -1;
  const strangers = installed.length ? apps.filter((name) => !installed.some((app) => isCalled(app, name))) : [];

  const unsure = strangers.filter((name) => !settled.includes(name));
  const knowsTyped = !!typed && (used.some((name) => sameApp(name, typed)) || installed.some((app) => isCalled(app, typed)));
  const left = !focused && !!typed && !knowsTyped;

  const asksWhatIsInstalled = apps.length > 0 || !!typed;
  useEffect(() => {
    if (asksWhatIsInstalled) void installedApps().then(setInstalled);
  }, [asksWhatIsInstalled]);

  useLayoutEffect(() => {
    if (!shown) return;
    const put = () => {
      const at = box.current?.getBoundingClientRect();
      if (!at) return;
      const below = window.innerHeight - at.bottom - GAP - EDGE;
      const top = box.current?.closest(".snip-page")?.getBoundingClientRect().top ?? 0;
      const above = at.top - top - GAP - EDGE;
      const up = below < Math.min(TALLEST, list.current?.scrollHeight ?? 0) && above > below;
      setPlace({
        left: at.left,
        width: Math.min(300, at.width),
        maxHeight: Math.min(TALLEST, up ? above : below),
        ...(up ? { bottom: window.innerHeight - at.top + GAP } : { top: at.bottom + GAP }),
      });
    };
    put();
    const moved = (event: Event) => { if (event.target !== list.current) put(); };
    window.addEventListener("resize", put);
    document.addEventListener("scroll", moved, true);
    return () => {
      window.removeEventListener("resize", put);
      document.removeEventListener("scroll", moved, true);
    };
  }, [shown, options.length, apps]);
  useEffect(() => {
    if (chosen >= 0) document.getElementById(`${id}-${chosen}`)?.scrollIntoView?.({ block: "nearest" });
  }, [chosen, id]);

  const properName = (name: string) => installed.find((app) => sameApp(app.name, name))?.name ?? used.find((app) => sameApp(app, name)) ?? name;
  const add = (added: string[], rest = "") => {
    setCursor(null);
    onChange({ apps: withApps(apps, added.map(properName)), typing: rest });
  };
  const settle = () => { if (!focused && knowsTyped) add([typed]); };
  const settleNow = useRef(settle);
  useEffect(() => { settleNow.current = settle; });
  useEffect(() => { settleNow.current(); }, [focused, knowsTyped]);
  const pick = ({ name }: Option) => {
    add([name]);
    setOpen(false);
  };
  const remove = (index: number) => {
    onChange({ apps: apps.filter((_, other) => other !== index), typing });
    quiet.current = document.activeElement !== field.current;
    field.current?.focus();
  };
  const move = (step: 1 | -1) => setCursor(chosen < 0 ? (step > 0 ? 0 : options.length - 1) : (chosen + step + options.length) % options.length);

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "Enter" && (typed || chosen >= 0) && !event.metaKey && !event.ctrlKey) {
      event.preventDefault();
      pick(chosen >= 0 ? options[chosen] : { name: typed });
    } else if (event.key === "Backspace" && !typing && apps.length) {
      event.preventDefault();
      remove(apps.length - 1);
    } else if (event.key === "Escape" && (shown || typing)) {
      event.preventDefault();
      event.stopPropagation();
      setOpen(false);
      setCursor(null);
      if (typing) onChange({ apps, typing: "" });
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (shown) move(event.key === "ArrowDown" ? 1 : -1);
      else setOpen(true);
    }
  };

  return (
    <div className="field snip-apps">
      <label htmlFor={id}>Works in</label>
      <div ref={box} className="snip-chips" onMouseDown={(event) => {
        if (event.target === event.currentTarget) event.preventDefault();
        if (event.target !== event.currentTarget && event.target !== field.current) return;
        field.current?.focus();
        setOpen(true);
      }}>
        {apps.map((app, index) => {
          const strange = strangers.includes(app);
          return (
            <span key={app} className={`snip-chip${strange ? " strange" : ""}`} title={strange ? `Nimble can't find ${app} on this computer` : undefined}>
              <span>{app}</span>
              <button type="button" aria-label={`Remove ${app}`} title={`Remove ${app}`} onClick={() => remove(index)}><Icon name="x" /></button>
            </span>
          );
        })}
        <input ref={field} id={id} type="text" className={left ? "left" : undefined} role="combobox" autoComplete="off" spellCheck={false} placeholder={apps.length ? "Add an app" : "Everywhere, or only the apps you add"} value={typing}
          aria-describedby={[left && `${id}-left`, unsure.length && `${id}-strange`].filter(Boolean).join(" ") || undefined} aria-expanded={shown} aria-autocomplete="list" aria-controls={`${id}-list`} aria-activedescendant={chosen >= 0 ? `${id}-${chosen}` : undefined}
          onKeyDown={onKeyDown}
          onFocus={() => {
            void installedApps().then(setInstalled);
            setFocused(true);
            setOpen(!quiet.current);
            quiet.current = false;
          }}
          onBlur={() => {
            setFocused(false);
            setOpen(false);
            setCursor(null);
          }}
          onChange={({ target: { value } }) => {
            setOpen(true);
            setCursor(null);
            const parts = value.split(",");
            const rest = parts.pop() ?? "";
            if (parts.length) add(parts, rest.trimStart());
            else onChange({ apps, typing: value });
          }} />
      </div>
      {left && <p id={`${id}-left`} className="msg" role="status">Nimble doesn't know an app called “{typed}”. Save adds it as typed. <button type="button" className="link-btn" onClick={() => {
        onChange({ apps, typing: "" });
        quiet.current = true;
        field.current?.focus();
      }}>Clear it</button></p>}
      {unsure.length > 0 && <p id={`${id}-strange`} className="msg" role="status">Nimble can't find {unsure.map((name) => `“${name}”`).join(" or ")} on this computer. Check the name if the snippet doesn't show there.</p>}
      {shown && createPortal(
        <div ref={list} id={`${id}-list`} role="listbox" aria-label="Apps" className="snip-suggest" style={place} onMouseDown={(event) => event.preventDefault()}>
          {options.map((option, index) => (
            <div key={option.typed ? "typed" : `app-${option.name}`} id={`${id}-${index}`} role="option" aria-selected={index === chosen} onClick={() => pick(option)}>
              {option.typed ? <Icon name="plus" /> : <AppTile name={option.name} app={option.app} size={18} />}
              <span>{option.typed ? `Use “${typed}”` : option.name}</span>
            </div>
          ))}
        </div>, document.body)}
    </div>
  );
}
