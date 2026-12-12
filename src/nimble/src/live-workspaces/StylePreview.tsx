import { useState } from "react";
import { Icon } from "../app/icons";
import type { Platform } from "../runtime/types";
import { chordId } from "./keyBindings";
import DemoDesktop from "./DemoDesktop";
import KeyboardView from "./KeyboardView";
import { Caps, KeyRange } from "./KeyCaps";
import {
  directionKeys, HYPER, joinChord, keyCapText, modifierCaps, moveModifier, shownDirections, snapLetterModifier,
  type BoundKey, type StyleChoice, type StyleContext, type StylePlan,
} from "./keyStyles";
import { useDemo } from "./useDemo";

const ARROWS = { left: "←", down: "↓", up: "↑", right: "→" } as const;

export function DirectionKeys({ choice, plan, context, pressed, onPress }: {
  choice: StyleChoice;
  plan: StylePlan;
  context: StyleContext;
  pressed: string | null;
  onPress: (key: BoundKey) => void;
}) {
  const { platform } = context;
  const keys = directionKeys(choice.style, context);
  const held = modifierCaps(choice.modifier, platform, choice.modifier === HYPER);
  return (
    <div className="direction-keys">
      <Caps caps={held} />
      <span aria-hidden="true">+</span>
      {shownDirections(choice.style).map((direction) => {
        const chord = joinChord(choice.modifier, keys[direction]);
        const key = plan.bound.find((key) => key.chord === chord && !key.own);
        const cap = keyCapText(keys[direction], platform);
        const name = `${choice.style === "snap" ? "Snap" : "Focus"} ${direction} with ${held.join(" ")} ${cap}`;
        if (!key) return <kbd key={direction} className="kc lost" title="Skipped">{cap}</kbd>;
        return (
          <button key={direction} type="button" className={`kc${pressed && chordId(pressed) === chordId(chord) ? " press" : ""}`} aria-label={name} onClick={() => onPress(key)}>
            {cap}{/^[A-Z]$/.test(cap) && <small aria-hidden="true">{ARROWS[direction]}</small>}
          </button>
        );
      })}
    </div>
  );
}

function has(plan: StylePlan, chord: string): boolean {
  return plan.bound.some((key) => !key.own && key.group !== "Service mode" && chordId(key.chord) === chordId(chord));
}

export function KeyRows({ choice, plan, context }: { choice: StyleChoice; plan: StylePlan; context: StyleContext }) {
  const { platform, workspaces } = context;
  const { style, modifier } = choice;
  const directions = directionKeys(style, context);
  const shown = shownDirections(style).map((direction) => directions[direction]);
  const count = Math.min(9, workspaces.length);
  const rows: [string, string, string[], string[]?][] = style === "snap"
    ? [["Maximise", modifier, ["Enter"]], ["Corners", snapLetterModifier("U", context), ["U", "I", "J", "K"]]]
    : [
      ["Move a window", moveModifier(choice, platform), shown],
      ...(count ? [["Switch Workspaces", modifier, ["1"], [count > 1 ? `1–${count}` : "1"]] as [string, string, string[], string[]]] : []),
      style === "scrolling" ? ["Take into or out of a column", modifier, ["BracketLeft", "BracketRight"]]
        : ["Tiles or Accordion", modifier, [style === "nimble" ? "T" : "Slash"]],
    ];
  return rows.map(([name, held, keys, labels]) => {
    const free = keys.filter((key) => has(plan, joinChord(held, key)));
    return (
      <div key={name} className="key-row">
        <span>{name}</span>
        {!free.length ? <span className="pill warn">Skipped</span>
          : labels ? <Caps caps={[...modifierCaps(held, platform, modifier === HYPER), ...labels]} size="xs" />
            : <KeyRange modifiers={held} keys={free} platform={platform} modifier={modifier} />}
      </div>
    );
  });
}

export default function StylePreview({ choice, plan, context, live = true, onAllKeys }: {
  choice: StyleChoice;
  plan: StylePlan;
  context: StyleContext;
  live?: boolean;
  onAllKeys: () => void;
}) {
  const [keyboard, setKeyboard] = useState(false);
  const { state, press } = useDemo(choice.style, plan.bound, context.workspaces, live && !keyboard);
  return (
    <div className="style-preview">
      {keyboard ? <KeyboardView plan={plan} modifier={choice.modifier} platform={context.platform} layout={context.layout} /> : (
        <div className="style-demo">
          <DemoDesktop {...state} workspaces={choice.style === "snap" ? [] : context.workspaces} />
          <div className="style-keys">
            <div className="key-row">
              <span>{choice.style === "snap" ? "Snap to a half" : choice.style === "scrolling" ? "Focus a column" : "Focus a window"}</span>
              <DirectionKeys choice={choice} plan={plan} context={context} pressed={state.pressed} onPress={press} />
            </div>
            <KeyRows choice={choice} plan={plan} context={context} />
            <small role="status">{state.said || "Click a direction key, or press the shortcut."}</small>
          </div>
        </div>
      )}
      <div className="style-actions">
        <SkippedKeys plan={plan} platform={context.platform} context={context} modifier={choice.modifier} />
        <button type="button" className="btn ghost sm" onClick={() => setKeyboard(!keyboard)}>
          <Icon name={keyboard ? "tiles" : "key"} />{keyboard ? "Show on a desktop" : "Show on a keyboard"}
        </button>
        <button type="button" className="btn ghost sm" onClick={onAllKeys}>See all keys</button>
      </div>
    </div>
  );
}

export function SkippedKeys({ plan, platform, context, modifier }: { plan: StylePlan; platform: Platform; context: StyleContext; modifier: string }) {
  const skipped = plan.skipped.filter((key) => key.group !== "Service mode");
  if (!skipped.length) return <span />;
  return (
    <details className="skipped-keys">
      <summary>{skipped.length === 1 ? "1 key skipped" : `${skipped.length} keys skipped`}</summary>
      <ul>{skipped.map((key) => (
        <li key={key.chord + key.command}>
          <span>{key.label}<small>{key.reason}</small></span>
          <Caps size="xs" caps={[...modifierCaps(key.chord.split("+").slice(0, -1).join("+"), platform, modifier === HYPER), keyCapText(key.chord.split("+").pop() ?? "", context.platform)]} />
        </li>
      ))}</ul>
    </details>
  );
}
