import { useState, type KeyboardEvent } from "react";
import Dialog from "../app/Dialog";
import Dropdown from "../app/Dropdown";
import { Icon } from "../app/icons";
import { moveRadio } from "../app/radioGroup";
import type { WorkspaceSnapshot } from "./api";
import { Caps, Chord, NoteText } from "./KeyCaps";
import StylePreview from "./StylePreview";
import KeySheet from "./KeySheet";
import {
  boundNow, compareKeys, defaultModifier, modifierName, modifiersFor, modifierCaps, planStyle, STYLE_ABOUT, STYLE_HINTS, STYLE_NAMES, styleNotes, styleSummary, TILING_STYLES,
  type BoundKey, type StyleChoice, type StyleContext, type StyleId, type StyleModifier, type StylePlan,
} from "./keyStyles";
import "./keyStyles.css";
import "../onboarding/onboarding.css";

export function StyleCards({ styles, value, defaultStyle, now, onChange }: {
  styles: StyleId[];
  value: StyleId;
  defaultStyle?: StyleId;
  now?: StyleId;
  onChange: (style: StyleId) => void;
}) {
  return (
    <div className="style-cards" role="radiogroup" aria-label="Key style" onKeyDown={moveRadio}>
      {styles.map((style, index) => (
        <button key={style} type="button" role="radio" className="style-card" aria-checked={style === value} tabIndex={style === value || (!index && !styles.includes(value)) ? 0 : -1}
          aria-label={`${STYLE_NAMES[style]}. ${STYLE_HINTS[style]}`} onClick={() => onChange(style)}>
          <span><b>{STYLE_NAMES[style]}</b>{style === defaultStyle && <span className="pill default">Default</span>}{style === now && <span className="pill">Now</span>}<i className="radio" /></span>
          <small>{STYLE_HINTS[style]}</small>
        </button>
      ))}
    </div>
  );
}

export function ModifierSelect({ choice, context, onChange }: { choice: StyleChoice; context: StyleContext; onChange: (modifier: StyleModifier) => void }) {
  const options = modifiersFor(context.platform, choice.style);
  if (options.length === 1) {
    return <span className="style-modifier"><small>Modifier</small><Caps caps={modifierCaps(options[0], context.platform)} /></span>;
  }
  return (
    <span className="style-modifier"><small>Modifier</small>
      <Dropdown label="Modifier" value={choice.modifier} options={options.map((modifier) => ({ value: modifier, label: modifierName(modifier, context.platform) }))}
        onChange={(modifier) => onChange(modifier as StyleModifier)} />
    </span>
  );
}

export function StyleNotes({ choice, context, onModifier }: { choice: StyleChoice; context: StyleContext; onModifier: (modifier: StyleModifier) => void }) {
  return styleNotes(choice, context).map(({ id, tone, parts }) => (
    <p key={id} className={`notice ${tone}`} role="note"><span><NoteText parts={parts} /></span>
      {id === "types" && tone === "warn" && <button type="button" className="btn sm" onClick={() => onModifier("Control+Alt")}>Use ⌃⌥</button>}</p>
  ));
}

export interface StyleChange {
  choice: StyleChoice;
  given: ReadonlySet<string>;
  current: StyleChoice | null;
  plan: StylePlan;
}

const LAYOUTS: Partial<Record<string, string>> = { accordion: "Accordion", scrolling: "Scrolling", zones: "Zones" };

export default function ChangeStyle({ snapshot, context, current, tiling, movable, busy, error, onApply, onClose }: {
  snapshot: WorkspaceSnapshot;
  context: StyleContext;
  current: StyleChoice | null;
  tiling: boolean;
  movable: boolean;
  busy: boolean;
  error?: string | null;
  onApply: (change: StyleChange) => void;
  onClose: () => void;
}) {
  const { platform, layout } = context;
  const [choice, setChoice] = useState<StyleChoice>(() => current ?? { style: "nimble", modifier: defaultModifier(platform, layout) });
  const [given, setGiven] = useState<ReadonlySet<string>>(new Set());
  const [all, setAll] = useState(false);
  const styles: StyleId[] = [...TILING_STYLES, ...(movable ? ["snap" as const] : [])];
  const plan = planStyle(choice, context, snapshot.tiling, current, given);
  const changes = compareKeys(boundNow(snapshot.tiling, current, context), plan.bound);
  const changed = changes.added.length + changes.replaced.length + changes.removed.length;
  const saved = snapshot.tiling?.layout;
  const snap = choice.style === "snap";
  const before = tiling ? LAYOUTS[saved ?? ""] ?? "Tiles" : "Off";
  const after = snap ? "Off" : choice.style === "scrolling" ? "Scrolling" : LAYOUTS[saved === "scrolling" ? "" : saved ?? ""] ?? "Tiles";
  const count = context.workspaces.length;
  const choose = (next: StyleChoice) => {
    setChoice(next);
    setGiven(new Set());
  };
  const pick = (style: StyleId) => {
    const modifiers = modifiersFor(platform, style);
    choose({ style, modifier: modifiers.includes(choice.modifier) && choice.style !== "snap" ? choice.modifier : defaultModifier(platform, layout, style) });
  };
  const give = (id: string, yes: boolean) => {
    const next = new Set(given);
    if (yes) next.add(id);
    else next.delete(id);
    setGiven(next);
  };
  const chord = (key: { chord: string; command?: string }, modifier: string | undefined = choice.modifier) =>
    <Chord chord={key.chord} command={key.command} platform={platform} layout={layout} modifier={modifier} />;
  const group = (title: string, keys: (BoundKey & { was?: BoundKey })[]) => keys.length > 0 && (
    <details key={title}>
      <summary>{keys.length} {title}</summary>
      <ul>{keys.map((key) => (
        <li key={`${key.group} ${key.chord}`}>
          <span>{key.label}{key.own && <span className="pill">Yours</span>}{key.was && key.was.label !== key.label && <small>Was {key.was.label}</small>}</span>
          <span>{key.was && key.was.chord !== key.chord && <>{chord(key.was, current?.modifier)} → </>}{chord(key)}</span>
        </li>
      ))}</ul>
    </details>
  );
  return (
    <>
      <Dialog page="titled" label="Change key style" title="Workspaces / Keys" className="change-style" onClose={onClose}
        headerActions={<button type="button" className="btn ghost" onClick={onClose}>Cancel</button>}
        footer={<>
          {error && <p className="why bad" role="alert"><Icon name="warn" />{error}</p>}
          <button type="button" className="btn ghost" onClick={() => setAll(true)}>See all keys</button>
          <button type="button" className="btn ink" disabled={busy || (!changed && before === after)} onClick={() => onApply({ choice, given, current, plan })}>Apply key style</button>
        </>}>
        <div className="dlg-body ob-body"><div className="ob-pane wide">
          <div className="ob-pair">
            <div className="ob-heading"><h3 tabIndex={-1} data-autofocus>Change key style</h3><p>{STYLE_ABOUT[choice.style]}</p></div>
            <ModifierSelect choice={choice} context={context} onChange={(modifier) => choose({ ...choice, modifier })} />
          </div>
          <StyleCards styles={styles} value={choice.style} now={current?.style} onChange={pick} />
          {snap && tiling && <p className="notice info" role="note"><span>This style turns off tiling. Your Workspaces are kept for later.</span></p>}
          {!snap && !tiling && <p className="notice info" role="note"><span>This style turns on tiling{count > 0 && `, with ${count} Workspace${count === 1 ? "" : "s"}`}.</span></p>}
          <StyleNotes choice={choice} context={context} onModifier={(modifier) => choose({ ...choice, modifier })} />
          <StylePreview key={choice.style} choice={choice} plan={plan} context={context} live={!all} />
          <section className="style-changes" aria-label="What changes">
            <div className="ob-pair"><h4>What changes</h4><small>{before !== after && `${before} → ${after}`}{before !== after && !plan.clashes.length && " · "}{!plan.clashes.length && "Keys you added stay yours."}</small></div>
            {plan.clashes.map((clash) => {
              const mine = !given.has(clash.id);
              return (
                <div key={clash.id} className="key-clash">
                  <p>{chord(clash)} is your key for <b>{clash.own}</b>{clash.service && " in service mode"}. This style uses it for <b>{clash.label}</b>.
                    {clash.movedTo && <> {clash.own} moves to {chord({ chord: clash.movedTo })}.</>}
                    {!mine && !clash.movedTo && <> No key is free for {clash.own}, so it loses its key.</>}</p>
                  <div className="key-choice" role="radiogroup" aria-label={`Who gets ${clash.service ? "service mode " : ""}${clash.chord}`} onKeyDown={(event: KeyboardEvent<HTMLDivElement>) => moveRadio(event)}>
                    <button type="button" role="radio" aria-checked={mine} tabIndex={mine ? 0 : -1} onClick={() => give(clash.id, false)}>Keep mine</button>
                    <button type="button" role="radio" aria-checked={!mine} tabIndex={mine ? -1 : 0} onClick={() => give(clash.id, true)}>Use {clash.label}</button>
                  </div>
                </div>
              );
            })}
            {changed ? <div className="change-groups">
              {group("added", changes.added)}{group("replaced", changes.replaced)}{group("kept", changes.kept)}{group("removed", changes.removed)}
            </div> : <p>Nothing changes. These are your keys now.</p>}
          </section>
        </div></div>
      </Dialog>
      {all && <KeySheet bound={plan.bound} leaders={[]} platform={platform} layout={layout} modifier={choice.modifier} note={styleSummary(choice, platform)} onClose={() => setAll(false)} />}
    </>
  );
}
