import { useEffect, useId, useLayoutEffect, useRef, useState, type CSSProperties, type FormEvent, type ReactNode, type RefObject } from "react";
import "../app/settings.css";
import { Segmented, Switch } from "../app/controls";
import { Icon } from "../app/icons";
import { useHost } from "../app/platform";
import { moveRadio } from "../app/radioGroup";
import type { Platform } from "../runtime/types";
import { useToast } from "../app/toast";
import { Card } from "../live-workspaces/PageParts";
import { highlight } from "./api";
import {
  rangeFill,
  COMPOSITOR_NAMES,
  MAX_PRESET_NAME,
  PRESETS,
  PREVIEW_SIZE,
  THUMB_RECTS,
  applyLook,
  choiceName,
  controlsFor,
  currentChoice,
  customLook,
  deletePreset,
  hexOf,
  markColor,
  parseIgnore,
  presetNameProblem,
  previewRects,
  radius,
  savePreset,
  swapFocus,
  thumbWidth,
  tune,
  waylandSnippet,
  type Choice,
  type HighlightRect,
  type HighlightSettings,
  type HighlightSupport,
  type Look,
  type Mark as MarkKind,
  type Motion,
  type Placement,
} from "./highlight";
import Mark, { Dim } from "./Mark";
import { useHighlight } from "./useHighlight";

type ColorChoice = "accent" | "system" | "desk" | "custom";

function colorChoice(color: string): ColorChoice {
  return color === "accent" || color === "system" || color === "desk" ? color : "custom";
}

function Row({ title, hint, children }: { title: string; hint?: string; children: ReactNode }) {
  return (
    <div className="focus-row">
      <b>{title}</b>
      <div className="focus-control">{children}</div>
      {hint && <p>{hint}</p>}
    </div>
  );
}

function Toggle({ title, hint, children }: { title: string; hint: string; children: ReactNode }) {
  return (
    <div className="focus-toggle">
      <div>
        <b>{title}</b>
        <p>{hint}</p>
      </div>
      {children}
    </div>
  );
}

function Range({ label, min, max, step = 1, value, unit, onChange }: { label: string; min: number; max: number; step?: number; value: number; unit: string; onChange: (value: number) => void }) {
  return (
    <span className="focus-range">
      <input
        type="range"
        aria-label={label}
        min={min}
        max={max}
        step={step}
        value={value}
        style={{ "--p": `${rangeFill(value, min, max)}%` } as CSSProperties}
        onChange={(event) => onChange(Number(event.target.value))}
      />
      <output className="mono">{value}{unit}</output>
    </span>
  );
}

function placed(rect: HighlightRect): CSSProperties {
  return { left: rect.x, top: rect.y, width: rect.width, height: rect.height };
}

function useSize(ref: RefObject<HTMLElement | null>): { width: number; height: number } | null {
  const [size, setSize] = useState<{ width: number; height: number } | null>(null);
  useLayoutEffect(() => {
    const element = ref.current;
    if (!element || typeof ResizeObserver === "undefined") return;
    const measure = () => {
      const { clientWidth: width, clientHeight: height } = element;
      if (width && height) setSize((current) => (current?.width === width && current.height === height ? current : { width, height }));
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [ref]);
  return size;
}

function Window({ rect, focused, round, testId }: { rect: HighlightRect; focused: boolean; round?: number; testId?: string }) {
  return (
    <div className={focused ? "focus-window" : "focus-window other"} style={{ ...placed(rect), borderRadius: round }} data-testid={testId}>
      <span className="focus-window-bar" />
      <span className="focus-window-text" />
    </div>
  );
}

function MotionCue({ settings, rect, from }: { settings: HighlightSettings; rect: HighlightRect; from: HighlightRect }) {
  if (settings.mark === "none" || settings.motion === "jump") return null;
  const style = { "--hl-color": markColor(settings, "var(--c1)") } as CSSProperties;
  if (settings.motion === "glide") {
    return <span className="focus-cue glide" style={{ ...style, ...placed(from) }} data-testid="motion-cue" />;
  }
  return <span className="focus-cue flash" style={{ ...style, ...placed(rect) }} data-testid="motion-cue" />;
}

function Thumb({ settings, platform }: { settings: HighlightSettings; platform: string }) {
  const { focused, other } = THUMB_RECTS;
  const shown = { ...settings, width: thumbWidth(settings.width) };
  return (
    <div className="focus-thumb" aria-hidden="true">
      <Window rect={other} focused={false} />
      <Dim settings={shown} rect={focused} platform={platform} />
      <Window rect={focused} focused round={radius(shown, platform)} />
      <MotionCue settings={shown} rect={focused} from={other} />
      <Mark settings={shown} rect={focused} deskColor="var(--c1)" signal={null} platform={platform} />
    </div>
  );
}

function Preview({ settings, platform }: { settings: HighlightSettings; platform: string }) {
  const box = useRef<HTMLDivElement>(null);
  const size = useSize(box);
  const [moved, setMoved] = useState(false);
  const [serial, setSerial] = useState(0);
  const [motion, setMotion] = useState(settings.motion);
  const { focused, other } = swapFocus(previewRects(size?.width ?? PREVIEW_SIZE.width, size?.height ?? PREVIEW_SIZE.height), moved);
  const ready = size !== null || typeof ResizeObserver === "undefined";
  const move = () => {
    setMoved((current) => !current);
    setSerial((current) => current + 1);
  };
  if (motion !== settings.motion) {
    setMotion(settings.motion);
    if (settings.mark !== "none" && settings.motion !== "jump") move();
  }
  return (
    <div className="focus-preview-box">
      <div ref={box} className="focus-preview" data-testid="focus-preview">
        {ready && (
          <>
            <Window rect={other} focused={false} />
            <Dim settings={settings} rect={focused} platform={platform} />
            <Window rect={focused} focused round={radius(settings, platform)} testId="focus-window" />
            <Mark settings={settings} rect={focused} deskColor="var(--c1)" signal={null} platform={platform} serial={serial} />
          </>
        )}
      </div>
      <button type="button" className="btn sm focus-move" onClick={move} title="Move focus to the other window to see the motion">
        <Icon name="play" />
        Move focus
      </button>
    </div>
  );
}

interface CardProps {
  name: string;
  hint: string;
  look: Look;
  settings: HighlightSettings;
  platform: string;
  checked: boolean;
  badge?: string;
  onChoose: () => void;
  onDelete?: () => void;
}

function PresetCard({ name, hint, look, settings, platform, checked, badge, onChoose, onDelete }: CardProps) {
  return (
    <div className="focus-preset" data-checked={checked || undefined}>
      <button type="button" role="radio" aria-checked={checked} tabIndex={checked ? 0 : -1} aria-label={name} title={hint} onClick={onChoose}>
        <Thumb settings={applyLook(settings, look)} platform={platform} />
        <span className="name">
          <span>{name}</span>
          {badge && <span className="badge">{badge}</span>}
        </span>
      </button>
      {checked && <Icon name="check" className="focus-preset-check" />}
      {onDelete && (
        <button type="button" className="focus-preset-delete" aria-label={`Delete ${name}`} title="Delete this preset" onClick={onDelete}>
          <Icon name="trash" />
        </button>
      )}
    </div>
  );
}

function choiceHint(choice: Choice): string {
  if (choice.kind === "preset") return PRESETS.find((preset) => preset.id === choice.id)?.hint ?? "";
  if (choice.kind === "saved") return "Your own preset.";
  return "Your own changes. Save them to keep them as a preset.";
}

function SaveForm({ settings, onSave, onCancel }: { settings: HighlightSettings; onSave: (name: string) => void; onCancel: () => void }) {
  const problemId = useId();
  const [name, setName] = useState("");
  const [tried, setTried] = useState(false);
  const problem = presetNameProblem(name);
  const replaces = settings.presets.some((preset) => preset.name.toLowerCase() === name.trim().toLowerCase());
  const submit = (event: FormEvent) => {
    event.preventDefault();
    setTried(true);
    if (!problem) onSave(name);
  };
  return (
    <form className="focus-save" data-unfinished onSubmit={submit} onKeyDown={(event) => event.key === "Escape" && onCancel()}>
      <input
        type="text"
        aria-label="Preset name"
        placeholder="Name this preset"
        maxLength={MAX_PRESET_NAME + 8}
        aria-invalid={(tried && !!problem) || undefined}
        aria-describedby={tried && problem ? problemId : undefined}
        value={name}
        autoFocus
        onChange={(event) => setName(event.target.value)}
      />
      <button type="submit" className="btn sm ink">{replaces ? "Replace" : "Save"}</button>
      <button type="button" className="btn sm ghost" onClick={onCancel}>Cancel</button>
      {tried && problem && <p id={problemId} className="msg warn" role="alert">{problem}</p>}
      {!problem && replaces && <p className="msg">Replaces your preset of the same name.</p>}
    </form>
  );
}

function SupportNote({ support, settings }: { support: HighlightSupport | null; settings: HighlightSettings }) {
  const toast = useToast();
  if (!support || support.backend === "macos" || support.backend === "windows" || support.backend === "compositor") return null;
  if (support.backend === "gnome") {
    return <p className="msg info">On GNOME, Nimble's extension draws a plain border. Colour, opacity, width, roundness, placement and skipped apps apply; glow, dimming, the other marks and motion don't.</p>;
  }
  if (support.backend === "x11") {
    return support.composited ? null : <p className="msg info">No compositor is running, so the mark is drawn solid, without glow or fading.</p>;
  }
  if (support.backend === "wayland") {
    const snippet = waylandSnippet(support.compositor, settings);
    if (!snippet || !support.compositor) {
      return <p className="msg warn">Wayland doesn't let apps draw over other windows. Your compositor's own focus border is the way to mark the focused window.</p>;
    }
    const name = COMPOSITOR_NAMES[support.compositor];
    const copy = () => {
      navigator.clipboard
        .writeText(snippet)
        .then(() => toast("Copied", "ok"))
        .catch(() => toast("Couldn't copy. Select the text and copy it instead.", "warn"));
    };
    return (
      <section className="focus-snippet" aria-label={`${name} snippet`}>
        <div className="focus-snippet-head">
          <div>
            <b>Draw it with {name}</b>
            <p>Wayland doesn't let apps draw over other windows. Add this to your {name} config to get the same mark from the compositor.</p>
          </div>
          <button type="button" className="btn sm" onClick={copy}>Copy</button>
        </div>
        <pre>{snippet}</pre>
      </section>
    );
  }
  return <p className="msg warn">The focus highlight isn't available on this system.</p>;
}

const IGNORE_HELP: Record<Platform, string> = {
  macos: "One per line: a bundle ID, program name or window class. Dialogs and system prompts are always skipped.",
  windows: "One per line: a program name, such as Code.exe. Dialogs and system prompts are always skipped.",
  linux: "One per line: a window class. Dialogs and system prompts are always skipped.",
};

export default function FocusSettings() {
  const { platform } = useHost();
  const toast = useToast();
  const [settings, save] = useHighlight();
  const [support, setSupport] = useState<HighlightSupport | null>(null);
  const [ignoreText, setIgnoreText] = useState<string | null>(null);
  const ignoreDraft = useRef<string | null>(null);
  const latest = useRef(settings);
  const saveIgnore = useRef(() => {});
  const [naming, setNaming] = useState(false);
  const saveButton = useRef<HTMLButtonElement>(null);
  const presetCards = useRef<HTMLDivElement>(null);
  const focusNext = useRef<{ card: string | null } | "save" | null>(null);

  useEffect(() => {
    const target = focusNext.current;
    if (target === null) return;
    const cards = [...(presetCards.current?.querySelectorAll<HTMLElement>("[role=radio]") ?? [])];
    const element = target === "save"
      ? saveButton.current
      : cards.find((card) => (target.card === null ? card.getAttribute("aria-checked") === "true" : card.getAttribute("aria-label") === target.card));
    if (!element) return;
    focusNext.current = null;
    element.focus();
  });

  useEffect(() => {
    highlight({ kind: "support" }).then(setSupport).catch(() => {});
  }, []);

  const replace = (next: HighlightSettings) => {
    save(next).catch((error: unknown) => toast(`Couldn't save: ${error instanceof Error ? error.message : String(error)}`, "warn"));
  };
  const change = (next: Partial<HighlightSettings>) => replace({ ...settings, ...next });
  useEffect(() => {
    latest.current = settings;
    saveIgnore.current = () => {
      const text = ignoreDraft.current;
      if (text === null) return;
      ignoreDraft.current = null;
      const ignore = parseIgnore(text);
      if (ignore.join("\n") !== settings.ignore.join("\n")) change({ ignore });
    };
  });
  useEffect(() => {
    if (ignoreText === null) return;
    const timer = window.setTimeout(() => saveIgnore.current(), 500);
    return () => window.clearTimeout(timer);
  }, [ignoreText]);
  useEffect(() => () => saveIgnore.current(), []);
  const shape = (next: Partial<Look>) => replace(tune(settings, next));
  const choice = currentChoice(settings);
  const custom = customLook(settings);
  const colour = colorChoice(settings.color);
  const shown = controlsFor(settings);
  const drawn = support?.backend !== "wayland" && support?.backend !== "none";
  const card = { settings, platform };

  return (
    <div className="focus-settings">
      <div className="focus-side">
      <section className="focus-card" aria-label="Preview">
        <Preview settings={settings} platform={platform} />
        <div className="focus-now">
          <p>
            <span>
              Showing <b>{choiceName(choice)}</b>
            </span>
            <span className="hint">{choiceHint(choice)}</span>
          </p>
          {choice.kind === "custom" && !naming && (
            <button ref={saveButton} type="button" className="btn sm" onClick={() => setNaming(true)}>
              <Icon name="plus" />
              Save as preset
            </button>
          )}
        </div>
        {naming && (
          <SaveForm
            settings={settings}
            onCancel={() => {
              focusNext.current = "save";
              setNaming(false);
            }}
            onSave={(name) => {
              focusNext.current = { card: name.trim() };
              replace(savePreset(settings, name));
              setNaming(false);
              toast(`Saved ${name.trim()}`, "ok");
            }}
          />
        )}
      </section>
      </div>
      <div className="wp-col">
      <section className="focus-card">
        <div className="focus-switch">
          <div>
            <b>Highlight the focused window</b>
            <p>{settings.enabled ? "Marks the window you're typing into." : "Off. Turn it on to mark the window you're typing into."}</p>
          </div>
          <Switch label="Highlight the focused window" checked={settings.enabled} disabled={!drawn && support !== null} onChange={(enabled) => change({ enabled })} />
        </div>
        <SupportNote support={support} settings={settings} />
      </section>

        <Card id="ws-focus-presets" title="Presets">
          <div ref={presetCards} className="focus-presets" role="radiogroup" aria-label="Presets" onKeyDown={moveRadio}>
            {PRESETS.map((preset) => (
              <PresetCard
                key={preset.id}
                {...card}
                name={preset.name}
                hint={preset.hint}
                look={preset.look}
                badge={preset.id === "frame" ? "Default" : undefined}
                checked={choice.kind === "preset" && choice.id === preset.id}
                onChoose={() => replace(applyLook(settings, preset.look))}
              />
            ))}
            {settings.presets.map((preset, index) => (
              <PresetCard
                key={`saved:${preset.name}`}
                {...card}
                name={preset.name}
                hint="Your own preset."
                look={preset}
                checked={choice.kind === "saved" && choice.name === preset.name}
                onChoose={() => replace(applyLook(settings, preset))}
                onDelete={() => {
                  focusNext.current = { card: null };
                  replace(deletePreset(settings, preset.name));
                  toast(`Deleted ${preset.name}`, "ok", { label: "Undo", run: () => {
                    const current = latest.current;
                    if (current.presets.some(({ name }) => name.toLowerCase() === preset.name.toLowerCase())) return;
                    replace({ ...current, presets: [...current.presets.slice(0, index), preset, ...current.presets.slice(index)] });
                  } });
                }}
              />
            ))}
            {custom && (
              <PresetCard
                {...card}
                name="Custom"
                hint={choice.kind === "custom" ? "Your changes. Save them to keep them as a preset." : "Your last changes, kept while you try presets."}
                look={custom}
                checked={choice.kind === "custom"}
                onChoose={() => replace(applyLook(settings, custom))}
              />
            )}
          </div>
          <p className="focus-note">Changing any part below keeps your changes under Custom, so trying a preset never loses them.</p>
        </Card>

        <div className="focus-parts">
        <Card id="ws-focus-shape" title="Shape">
          <Row title="Style">
            <Segmented<MarkKind> size="sm" full label="Style" value={settings.mark} onChange={(mark) => shape({ mark })} options={[
              { value: "frame", label: "Frame" },
              { value: "aura", label: "Aura" },
              { value: "corners", label: "Corners" },
              { value: "tag", label: "Tag" },
              { value: "none", label: "None" },
            ]} />
          </Row>
          {shown.mark && (
            <>
              <Row title="Width">
                <Range label="Width" min={1} max={12} value={settings.width} unit=" px" onChange={(width) => shape({ width })} />
              </Row>
              <Row title="Roundness">
                <span className="focus-round">
                  <label className="focus-inline">
                    <Switch label="Match the window's corners" checked={settings.roundness === "auto"} onChange={(auto) => shape({ roundness: auto ? "auto" : 16 })} />
                    <span aria-hidden="true">Match window</span>
                  </label>
                  {settings.roundness !== "auto" && <Range label="Roundness" min={0} max={24} value={settings.roundness} unit=" px" onChange={(roundness) => shape({ roundness })} />}
                </span>
              </Row>
              <Row title="Placement">
                <Segmented<Placement> size="sm" full label="Placement" value={settings.placement} onChange={(placement) => shape({ placement })} options={[
                  { value: "outside", label: "Outside" },
                  { value: "center", label: "On the edge" },
                  { value: "inside", label: "Inside" },
                ]} />
              </Row>
            </>
          )}
          {!shown.mark && <p className="focus-note">No mark: only dimming under Effects shows which window has focus.</p>}
        </Card>

        {shown.mark && (
          <Card id="ws-focus-colour" title="Colour">
            <Row title="Colour" hint={colour === "desk" ? "Uses the Workspace colour. Windows without a Workspace use the accent." : undefined}>
              <span className="focus-color">
                <Segmented<ColorChoice> size="sm" full label="Colour" value={colour} onChange={(next) => shape({ color: next === "custom" ? hexOf(settings.color) : next })} options={[
                  { value: "accent", label: "Accent" },
                  { value: "system", label: "System" },
                  { value: "desk", label: "Workspace" },
                  { value: "custom", label: "Custom" },
                ]} />
                {colour === "custom" && <input type="color" aria-label="Custom colour" value={hexOf(settings.color)} onChange={(event) => shape({ color: event.target.value.toLowerCase() })} />}
              </span>
            </Row>
            <Row title="Opacity">
              <Range label="Opacity" min={10} max={100} value={settings.opacity} unit="%" onChange={(opacity) => shape({ opacity })} />
            </Row>
            {shown.blend && (
              <Row title="Blend">
                <Range label="Blend" min={0} max={100} value={settings.blend} unit="%" onChange={(blend) => shape({ blend })} />
              </Row>
            )}
          </Card>
        )}

        <Card id="ws-focus-effects" title="Effects">
          <Row title="Dim others">
            <span className="focus-round">
              <Switch label="Dim others" checked={shown.dimming} onChange={(on) => shape({ dimOthers: on ? 30 : 0 })} />
              {shown.dimming && <Range label="Dim other windows" min={5} max={60} value={settings.dimOthers} unit="%" onChange={(dimOthers) => shape({ dimOthers })} />}
            </span>
          </Row>
          {shown.mark && (
            <Row title="Motion" hint="Use Move focus under the preview to see it.">
              <Segmented<Motion> size="sm" full label="Motion" value={settings.motion} onChange={(motion) => shape({ motion })} options={[
                { value: "jump", label: "Jump" },
                { value: "glide", label: "Glide" },
                { value: "flash", label: "Flash" },
              ]} />
            </Row>
          )}
        </Card>

        <Card id="ws-focus-when" title="When it shows">
          <Toggle title="Signals" hint="Amber while a leader menu is open, dashed while window management is paused.">
            <Switch label="Signals" checked={settings.signals} onChange={(signals) => change({ signals })} />
          </Toggle>
          <Toggle title="Full screen" hint="No mark over a full-screen window.">
            <Switch label="Hide in full screen" checked={settings.hideInFullScreen} onChange={(hideInFullScreen) => change({ hideInFullScreen })} />
          </Toggle>
          <Toggle title="While moving" hint="Hide the mark while the window is dragged or resized, and show it again once it stops.">
            <Switch label="Hide while moving" checked={settings.hideWhileMoving} onChange={(hideWhileMoving) => change({ hideWhileMoving })} />
          </Toggle>
          <div className="focus-toggle focus-wide">
            <b>Skip these apps</b>
            <p>{IGNORE_HELP[platform]}</p>
            <textarea
              aria-label="Skip these apps"
              rows={2}
              value={ignoreText ?? settings.ignore.join("\n")}
              onChange={(event) => {
                ignoreDraft.current = event.target.value;
                setIgnoreText(event.target.value);
              }}
              onBlur={() => {
                saveIgnore.current();
                setIgnoreText(null);
              }}
            />
          </div>
        </Card>
        </div>
      </div>
    </div>
  );
}
