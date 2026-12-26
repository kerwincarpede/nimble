import { useEffect, useRef, useState } from "react";
import { Switch } from "../../../app/controls";
import { useHost } from "../../../app/platform";
import { parseIgnore, type HighlightSettings } from "../../../focus/highlight";
import type { Platform } from "../../../runtime/types";

const SAVE_DELAY = 500;

const IGNORE_HELP: Record<Platform, string> = {
  macos: "One per line: an app name, such as Safari, or a bundle ID. Dialogs and system prompts are always skipped.",
  windows: "One per line: a program name, such as Code.exe. Dialogs and system prompts are always skipped.",
  linux: "One per line: a window class. Dialogs and system prompts are always skipped.",
};

type Toggle = "signals" | "hideInFullScreen" | "hideWhileMoving";

const TOGGLES: { key: Toggle; label: string; hint: string }[] = [
  { key: "signals", label: "Show signals", hint: "Amber while a leader menu is open, dashed while window management is paused." },
  { key: "hideInFullScreen", label: "Hide in full screen", hint: "No mark over a full-screen window." },
  { key: "hideWhileMoving", label: "Hide while moving", hint: "Hides the mark while you drag or resize a window." },
];

function SkippedApps({ ignore, onIgnore }: { ignore: string[]; onIgnore: (ignore: string[]) => void }) {
  const { platform } = useHost();
  const [text, setText] = useState<string | null>(null);
  const pending = useRef<string | null>(null);
  const save = useRef(() => {});
  useEffect(() => {
    save.current = () => {
      const typed = pending.current;
      if (typed === null) return;
      pending.current = null;
      const next = parseIgnore(typed);
      if (next.join("\n") !== ignore.join("\n")) onIgnore(next);
    };
  });
  useEffect(() => {
    if (text === null) return;
    const timer = window.setTimeout(() => save.current(), SAVE_DELAY);
    return () => window.clearTimeout(timer);
  }, [text]);
  useEffect(() => () => save.current(), []);
  return (
    <div className="fd-skip">
      <b>Skip these apps</b>
      <p id="focus-skip-help">{IGNORE_HELP[platform]}</p>
      <textarea
        aria-label="Skip these apps"
        aria-describedby="focus-skip-help"
        rows={3}
        spellCheck={false}
        value={text ?? ignore.join("\n")}
        onChange={(event) => {
          pending.current = event.target.value;
          setText(event.target.value);
        }}
        onBlur={() => {
          save.current();
          setText(null);
        }}
      />
    </div>
  );
}

export default function FocusWhen({ highlight, onHighlight }: { highlight: HighlightSettings; onHighlight: (next: HighlightSettings) => Promise<boolean> }) {
  return (
    <section className="fd-when" aria-labelledby="focus-when">
      <header>
        <h3 id="focus-when">When it shows</h3>
        <span className="tag">Every theme</span>
      </header>
      <div className="fd-when-parts">
        <div>
          {TOGGLES.map(({ key, label, hint }) => (
            <div key={key} className="fd-toggle">
              <div>
                <b>{label}</b>
                <p id={`focus-${key}`}>{hint}</p>
              </div>
              <Switch label={label} describedBy={`focus-${key}`} checked={highlight[key]} onChange={(on) => void onHighlight({ ...highlight, [key]: on })} />
            </div>
          ))}
        </div>
        <SkippedApps ignore={highlight.ignore} onIgnore={(ignore) => void onHighlight({ ...highlight, ignore })} />
      </div>
    </section>
  );
}
