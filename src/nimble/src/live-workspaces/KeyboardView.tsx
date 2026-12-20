import { useRef, useState, type KeyboardEvent } from "react";
import type { KeyLayout, Platform } from "../runtime/types";
import { canonicalKey, chordCaps, HYPER, keyCapText, keyLayers, modifierCaps, type BoundKey, type SkippedKey, type StylePlan } from "./keyStyles";

type KeyCell = [string, number?];

function keyRows(platform: Platform): KeyCell[][] {
  const left: KeyCell[] = platform === "macos" ? [["Control", 1.25], ["Alt", 1.25], ["Super", 1.25]] : [["Control", 1.25], ["Super", 1.25], ["Alt", 1.25]];
  const right: KeyCell[] = platform === "macos" ? [["SuperRight", 1.5], ["AltRight", 1.5]] : [["AltRight", 1.5], ["ControlRight", 1.5]];
  return [
    [["Backquote"], ["1"], ["2"], ["3"], ["4"], ["5"], ["6"], ["7"], ["8"], ["9"], ["0"], ["Minus"], ["Equal"], ["Backspace", 2], ["Home"]],
    [["Tab", 1.5], ["Q"], ["W"], ["E"], ["R"], ["T"], ["Y"], ["U"], ["I"], ["O"], ["P"], ["BracketLeft"], ["BracketRight"], ["Backslash", 1.5], ["PageUp"]],
    [["CapsLock", 1.75], ["A"], ["S"], ["D"], ["F"], ["G"], ["H"], ["J"], ["K"], ["L"], ["Semicolon"], ["Quote"], ["Enter", 2.25], ["PageDown"]],
    [["Shift", 2.25], ["Z"], ["X"], ["C"], ["V"], ["B"], ["N"], ["M"], ["Comma"], ["Period"], ["Slash"], ["ShiftRight", 1.75], ["ArrowUp"], ["End"]],
    [...left, ["Space", 5.25], ...right, ["fn"], ["ArrowLeft"], ["ArrowDown"], ["ArrowRight"]],
  ];
}

const MODIFIER_KEY = /^(Control|Alt|Super|Shift)(Right)?$/;

function printed(code: string, platform: Platform): string {
  const modifier = MODIFIER_KEY.exec(code);
  if (modifier) return modifierCaps(modifier[1], platform)[0];
  if (code === "Space") return "";
  if (code === "CapsLock") return platform === "macos" ? "⇪" : "Caps";
  if (code === "Backspace") return platform === "macos" ? "⌫" : "Back";
  if (code === "Tab" && platform === "macos") return "⇥";
  if (code === "Enter" && platform === "macos") return "↩";
  return keyCapText(code, platform);
}

const SHORT: Record<string, string> = {
  "Previous window": "Prev", "Next window": "Next", "Even out sizes": "Even", "Tiles or Accordion": "Group", "Float or tile": "Float", "Full screen": "Full",
  "Previous Workspace": "Prev", "Next Workspace": "Next", "Send to previous and follow": "Send ←", "Send to next and follow": "Send →", "Last Workspace": "Last",
  "Focus next display": "Display", "Send to next display and follow": "Display", "Focus display left": "Disp ←", "Focus display right": "Disp →",
  "Send to display left": "Disp ←", "Send to display right": "Disp →", "Next layout": "Layout", "Choose a layout": "Choose", "Service mode": "Service",
  "Focus Workspace bar": "Bar", "Keep display awake": "Awake", "Show or hide Nimble": "Nimble", "Show my keys": "Keys",
  "Take into column": "Take in", "Take out of column": "Take out", "Narrow column": "Narrow", "Widen column": "Widen", "Cycle widths": "Widths",
  "Maximise column": "Widest", "Centre column": "Centre", "Close other windows": "Close", "Pause management": "Pause", "Shrink repeatedly": "Shrink", "Grow repeatedly": "Grow",
  "Accordion": "Accord.", "Scrolling": "Scroll", "Left two-thirds": "Left ⅔", "Right two-thirds": "Right ⅔", "Left third": "Left ⅓", "Middle third": "Mid ⅓", "Right third": "Right ⅓",
  "Left half": "Left", "Right half": "Right", "Top half": "Top", "Bottom half": "Bottom", "Top left": "Top L", "Top right": "Top R", "Bottom left": "Btm L", "Bottom right": "Btm R",
  "Previous display": "Disp ←", "Next display": "Disp →", "Maximise": "Fill",
};
const ARROWS: Record<string, string> = { left: "←", down: "↓", up: "↑", right: "→" };

function short(key: BoundKey | SkippedKey): string {
  if ("reason" in key) return "Skip";
  if (key.own) return "Yours";
  const aimed = /^(Focus|Move|Join group) (left|down|up|right)$/.exec(key.label);
  if (aimed) return `${aimed[1].split(" ")[0]} ${ARROWS[aimed[2]]}`;
  if (key.label.startsWith("Go to ")) return "Go";
  return SHORT[key.label] ?? (key.label.startsWith("Send to ") ? "Send" : key.label);
}

function groupClass(key: BoundKey | SkippedKey): string {
  return `g-${{ Windows: "windows", Workspaces: "workspaces", Displays: "displays", "Layouts & modes": "layouts", "Service mode": "layouts", Mouse: "other", Other: "other" }[key.group]}`;
}

export default function KeyboardView({ plan, modifier, platform, layout }: {
  plan: Pick<StylePlan, "bound" | "skipped">;
  modifier: string;
  platform: Platform;
  layout: KeyLayout;
}) {
  const layers = keyLayers(plan, modifier);
  const [chosen, setChosen] = useState<string | null>(null);
  const [pointed, setPointed] = useState<string | null>(null);
  const grid = useRef<HTMLDivElement>(null);
  const layer = layers.find(({ id }) => id === chosen) ?? layers[0];
  if (!layer) return null;
  const hyper = modifier === HYPER;
  const rows = keyRows(platform);
  const name = (id: string) => (id === "service" ? "Service mode" : modifierCaps(id, platform, hyper).join(platform === "macos" ? "" : " + ") || "No modifier");
  const held = new Set(layer.service ? [] : layer.id.split("+").filter(Boolean));
  const holds = (code: string) => {
    if (code === "CapsLock") return hyper && ["control", "alt", "super"].every((part) => held.has(part));
    return !(hyper && held.has("super")) && held.has(code.toLowerCase()) && ["Control", "Alt", "Super", "Shift"].includes(code);
  };
  const entry = plan.bound.find((key) => key.command === "service");
  const codes = rows.flat().map(([code]) => code).filter((code) => layer.keys.has(canonicalKey(code)));
  const first = pointed && codes.includes(pointed) ? pointed : codes[0];
  const shown = pointed ? layer.keys.get(canonicalKey(pointed)) : undefined;
  const choose = (id: string) => {
    setChosen(id);
    setPointed(null);
  };
  const onTabs = (event: KeyboardEvent<HTMLDivElement>) => {
    const at = layers.indexOf(layer);
    const to = { ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: layers.length - 1 }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    const next = layers[(to + layers.length) % layers.length];
    choose(next.id);
    event.currentTarget.querySelectorAll<HTMLButtonElement>('[role="tab"]')[layers.indexOf(next)]?.focus();
  };
  const onGrid = (event: KeyboardEvent<HTMLDivElement>) => {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const next = codes[(codes.indexOf(first) + step + codes.length) % codes.length];
    setPointed(next);
    grid.current?.querySelector<HTMLButtonElement>(`[data-key="${next}"]`)?.focus();
  };
  const groups = [...new Map([...layer.keys.values()].map((key) => [groupClass(key), key.group === "Service mode" ? "Layouts & modes" : key.group]))];
  const caps = ({ chord, command }: BoundKey | SkippedKey) => chordCaps(chord, platform, layout, hyper, command);
  return (
    <div className="key-board">
      <div className="key-board-head">
        <div className="key-tabs" role="tablist" aria-label="Keys to hold" onKeyDown={onTabs}>
          {layers.map(({ id }) => (
            <button key={id} type="button" role="tab" aria-selected={id === layer.id} tabIndex={id === layer.id ? 0 : -1} onClick={() => choose(id)}>{name(id)}</button>
          ))}
        </div>
        <div className="key-legend" aria-hidden="true">{groups.map(([id, label]) => <span key={id}><i className={id} />{label}</span>)}</div>
      </div>
      <div ref={grid} className="key-rows" role="tabpanel" aria-label="Keyboard. Use the arrow keys to move between keys." onKeyDown={onGrid}>
        {rows.map((row, index) => (
          <div key={index}>{row.map(([code, width = 1]) => {
            const key = layer.keys.get(canonicalKey(code));
            const cap = printed(code, platform);
            if (!key) return <span key={code} className={`key-cell${holds(code) ? " held" : ""}`} style={{ flexGrow: width }} aria-hidden="true">{cap}{holds(code) && <small>Hold</small>}</span>;
            const reason = "reason" in key ? key.reason : null;
            return (
              <button key={code} type="button" data-key={code} tabIndex={code === first ? 0 : -1} style={{ flexGrow: width }}
                className={`key-cell ${groupClass(key)}${reason ? " skip" : ""}${code === pointed ? " on" : ""}`}
                aria-label={`${caps(key).join(" ")}, ${key.label}${reason ? `, skipped. ${reason}` : ""}`}
                onMouseEnter={() => setPointed(code)} onFocus={() => setPointed(code)} onClick={() => setPointed(code)}>
                {cap || "Space"}<small>{short(key)}</small>
              </button>
            );
          })}</div>
        ))}
      </div>
      <p className="key-line" role="status">
        {shown ? <><span className="key-set">{caps(shown).map((cap) => <kbd key={cap} className="kc xs">{cap}</kbd>)}</span> {shown.label}
          {"reason" in shown ? <span className="pill warn">Skipped. {shown.reason}</span> : "own" in shown && shown.own ? <span className="pill">Yours</span> : null}</>
          : layer.service ? <>Press {entry ? <span className="key-set">{caps(entry).map((cap) => <kbd key={cap} className="kc xs">{cap}</kbd>)}</span> : "your service mode key"} first, then one of these. Esc leaves.</>
            : "Point at a key to see what it does."}
      </p>
    </div>
  );
}
