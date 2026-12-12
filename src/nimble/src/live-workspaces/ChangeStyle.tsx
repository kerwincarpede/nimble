import { useState, type KeyboardEvent } from "react";
import Dialog from "../app/Dialog";
import { Icon } from "../app/icons";
import { moveRadio } from "../app/radioGroup";
import type { WorkspaceSnapshot } from "./api";
import { chordId } from "./keyBindings";
import { Caps, Chord } from "./KeyCaps";
import StylePreview from "./StylePreview";
import KeySheet from "./KeySheet";
import {
  boundNow, compareKeys, defaultModifier, HYPER, modifiersFor, modifierCaps, planStyle, STYLE_HINTS, STYLE_NAMES, styleNotes, TILING_STYLES,
  type BoundKey, type StyleChoice, type StyleContext, type StyleId, type StyleModifier, type StylePlan,
} from "./keyStyles";
import "./keyStyles.css";

const MODIFIER_NAMES: Record<StyleModifier, string> = { Alt: "Option ⌥", "Control+Alt": "Control + Option ⌃⌥", "Control+Alt+Super": "Hyper" };

export function StyleCards({ styles, value, defaultStyle, now, onChange }: {
  styles: StyleId[];
  value: StyleId;
  defaultStyle?: StyleId;
  now?: StyleId;
  onChange: (style: StyleId) => void;
}) {
  return (
    <div className="style-cards" role="radiogroup" aria-label="Key style" onKeyDown={moveRadio}>
      {styles.map((style) => (
        <button key={style} type="button" role="radio" className="style-card" aria-checked={style === value} tabIndex={style === value ? 0 : -1}
          aria-label={`${STYLE_NAMES[style]}. ${STYLE_HINTS[style]}`} onClick={() => onChange(style)}>
          <span><b>{STYLE_NAMES[style]}</b>{style === defaultStyle && <span className="pill">Default</span>}{style === now && <span className="pill">Now</span>}</span>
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
    <label className="style-modifier"><small>Modifier</small>
      <select value={choice.modifier} onChange={(event) => onChange(event.target.value as StyleModifier)}>
        {options.map((modifier) => <option key={modifier} value={modifier}>{MODIFIER_NAMES[modifier]}</option>)}
      </select>
    </label>
  );
}

export function StyleNotes({ choice, context }: { choice: StyleChoice; context: StyleContext }) {
  return styleNotes(choice, context).map(({ tone, text }) => (
    <p key={text} className={`notice ${tone}`} role="note"><Icon name={tone === "warn" ? "warn" : "info"} /><span>{text}</span></p>
  ));
}

export interface StyleChange {
  choice: StyleChoice;
  given: ReadonlySet<string>;
  current: StyleChoice | null;
  plan: StylePlan;
}

export default function ChangeStyle({ snapshot, context, current, tiling, movable, busy, onApply, onClose }: {
  snapshot: WorkspaceSnapshot;
  context: StyleContext;
  current: StyleChoice | null;
  tiling: boolean;
  movable: boolean;
  busy: boolean;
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
  const pick = (style: StyleId) => {
    const modifiers = modifiersFor(platform, style);
    setChoice({ style, modifier: modifiers.includes(choice.modifier) && choice.style !== "snap" ? choice.modifier : defaultModifier(platform, layout, style) });
  };
  const give = (chord: string, yes: boolean) => {
    const next = new Set(given);
    if (yes) next.add(chordId(chord));
    else next.delete(chordId(chord));
    setGiven(next);
  };
  const group = (title: string, keys: (BoundKey & { was?: BoundKey })[]) => keys.length > 0 && (
    <details key={title}>
      <summary>{keys.length} {title}</summary>
      <ul>{keys.map((key) => (
        <li key={`${key.group} ${key.chord}`}>
          <span>{key.label}{key.own && <span className="pill">Yours</span>}{key.was && key.was.label !== key.label && <small>Was {key.was.label}</small>}</span>
          <span>{key.was && key.was.chord !== key.chord && <><Chord chord={key.was.chord} platform={platform} layout={layout} modifier={current?.modifier} /> → </>}
            <Chord chord={key.chord} platform={platform} layout={layout} modifier={choice.modifier} /></span>
        </li>
      ))}</ul>
    </details>
  );
  return (
    <>
      <Dialog title="Change key style" className="change-style" onClose={onClose} headerActions={<ModifierSelect choice={choice} context={context} onChange={(modifier) => setChoice({ ...choice, modifier })} />}
        footer={<>
          <button type="button" className="btn ghost" onClick={onClose}>Cancel</button>
          <button type="button" className="btn ink" disabled={busy || !changed} onClick={() => onApply({ choice, given, current, plan })}>Apply key style</button>
        </>}>
        <div className="dlg-body">
          <StyleCards styles={styles} value={choice.style} now={current?.style} onChange={pick} />
          {choice.style === "snap" && tiling && <p className="notice info" role="note"><Icon name="info" /><span>This style turns off window management. Your Workspaces are kept for later.</span></p>}
          {choice.style !== "snap" && !tiling && <p className="notice info" role="note"><Icon name="info" /><span>These keys work once Nimble manages windows. Applying this style turns it on.</span></p>}
          <StyleNotes choice={choice} context={context} />
          <StylePreview key={choice.style} choice={choice} plan={plan} context={context} live={!all} onAllKeys={() => setAll(true)} />
          <section className="style-changes" aria-label="What changes">
            <h3>What changes</h3>
            {plan.clashes.map((clash) => {
              const mine = !given.has(chordId(clash.chord));
              return (
                <div key={clash.chord} className="key-clash">
                  <p><Chord chord={clash.chord} platform={platform} layout={layout} modifier={choice.modifier} /> is your key for <b>{clash.own}</b>. This style uses it for <b>{clash.label}</b>.
                    {clash.movedTo && <> {clash.own} moves to <Chord chord={clash.movedTo} platform={platform} layout={layout} modifier={choice.modifier} />.</>}
                    {!mine && !clash.movedTo && <> No key is free for {clash.own}, so it loses its key.</>}</p>
                  <div className="key-choice" role="radiogroup" aria-label={`Who gets ${clash.chord}`} onKeyDown={(event: KeyboardEvent<HTMLDivElement>) => moveRadio(event)}>
                    <button type="button" role="radio" aria-checked={mine} tabIndex={mine ? 0 : -1} onClick={() => give(clash.chord, false)}>Keep mine</button>
                    <button type="button" role="radio" aria-checked={!mine} tabIndex={mine ? -1 : 0} onClick={() => give(clash.chord, true)}>Use {clash.label}</button>
                  </div>
                </div>
              );
            })}
            {changed ? <div className="change-groups">
              {group("added", changes.added)}{group("replaced", changes.replaced)}{group("kept", changes.kept)}{group("removed", changes.removed)}
            </div> : <p>Nothing changes. These are your keys now.</p>}
          </section>
        </div>
      </Dialog>
      {all && <KeySheet bound={plan.bound} leaders={[]} platform={platform} layout={layout} modifier={choice.modifier} note={`${STYLE_NAMES[choice.style]} · ${modifierCaps(choice.modifier, platform, choice.modifier === HYPER).join(" ")}`} onClose={() => setAll(false)} />}
    </>
  );
}
