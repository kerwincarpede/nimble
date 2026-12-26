import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";
import FileText from "../app/FileText";
import { Segmented, Switch } from "../app/controls";
import { useReducedMotion } from "../app/motion";
import { moveRadio } from "../app/radioGroup";
import { useHost } from "../app/platform";
import { useConfigReload, useLatestReply } from "../runtime/usePageEvent";
import { leader as request } from "./api";
import { DEFAULT_MENU_SETTINGS, MAX_ROUNDNESS, MAX_SEE_THROUGH, SPOTS, type MenuMotion, type MenuScreen, type MenuSettings } from "./menuSettings";
import { useAutosave } from "./useAutosave";
import "./menuSettings.css";

const MOTIONS: { value: MenuMotion; label: string; text: string }[] = [
  { value: "lively", label: "Lively", text: "The menu settles into place and its keys follow." },
  { value: "calm", label: "Calm", text: "The menu fades, with nothing sliding." },
  { value: "off", label: "Off", text: "The menu appears at once." },
];

export default function MenuSettingsSection() {
  const { platform, wayland, compositor } = useHost();
  const still = useReducedMotion();
  const [autosave, setAutosave] = useAutosave();
  const [settings, setSettings] = useState<MenuSettings | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const stored = useRef<MenuSettings | null>(null);
  const saving = useRef(false);
  const waiting = useRef<MenuSettings | null>(null);

  const replies = useLatestReply();

  const load = useCallback(() => {
    if (saving.current) return;
    const current = replies.ask();
    request({ kind: "menuSettings" })
      .then((loaded) => {
        if (!current()) return;
        if (!stored.current) setMessage(null);
        stored.current = loaded;
        setSettings(loaded);
      })
      .catch((e: unknown) => { if (current() && !stored.current) setMessage(String(e)); });
  }, [replies]);
  useEffect(load, [load]);
  useConfigReload(load, { focus: true });

  const save = (next: MenuSettings) => {
    saving.current = true;
    replies.settle();
    request({ kind: "setMenuSettings", settings: next })
      .then((saved) => {
        stored.current = saved;
        if (!waiting.current) setSettings(saved);
      })
      .catch((e: unknown) => {
        if (waiting.current) return;
        if (stored.current) setSettings(stored.current);
        setMessage(String(e));
      })
      .finally(() => {
        saving.current = false;
        const pending = waiting.current;
        waiting.current = null;
        if (pending) save(pending);
      });
  };

  const change = (patch: Partial<MenuSettings>) => {
    if (!settings) return;
    const next = { ...settings, ...patch };
    if (!stored.current) stored.current = settings;
    setSettings(next);
    setMessage(null);
    if (saving.current) waiting.current = next;
    else save(next);
  };

  const motion = MOTIONS.find((option) => option.value === settings?.motion) ?? MOTIONS[0];
  return (
    <>
      <div>
        <h3>Leader menu</h3>
        <p className="sub">The menu takes its look from the Workspace bar on the display it opens on. These settings stay on this computer.</p>
      </div>
      {settings && (
        <section className="set-group">
          {wayland || compositor ? (
            <div className="set-row">
              <div>
                <b>Where it opens</b>
                <p>Wayland session. Your desktop decides where the menu opens and on which screen.</p>
              </div>
            </div>
          ) : (
            <>
              <div className="set-row">
                <div>
                  <b>Where it opens</b>
                  <p>{settings.place === "pointer" ? "Centred on the pointer, kept on its screen." : "Pick a spot on the screen."}</p>
                </div>
                <div className="mset-place" role="radiogroup" aria-label="Where the menu opens" onKeyDown={moveRadio}>
                  <div className="mset-spots">
                    {SPOTS.map((spot) => (
                      <button
                        key={spot.place}
                        type="button"
                        role="radio"
                        aria-checked={settings.place === spot.place}
                        tabIndex={settings.place === spot.place ? 0 : -1}
                        aria-label={spot.label}
                        title={spot.label}
                        className="mset-spot"
                        onClick={() => change({ place: spot.place })}
                      />
                    ))}
                  </div>
                  <button type="button" role="radio" aria-checked={settings.place === "pointer"} tabIndex={settings.place === "pointer" ? 0 : -1} className="btn sm mset-pointer" onClick={() => change({ place: "pointer" })}>
                    At the pointer
                  </button>
                </div>
              </div>
              <div className="set-row">
                <div>
                  <b>Screen</b>
                  <p>{settings.screen === "pointer" ? "The screen the pointer is on." : "Your main screen."}</p>
                </div>
                <Segmented<MenuScreen>
                  label="Screen"
                  size="sm"
                  value={settings.screen}
                  onChange={(screen) => change({ screen })}
                  options={[
                    { value: "pointer", label: "Pointer's screen" },
                    { value: "main", label: "Main screen" },
                  ]}
                />
              </div>
            </>
          )}
          <div className="set-row">
            <div>
              <b>See-through</b>
              <p>{settings.seeThrough === DEFAULT_MENU_SETTINGS.seeThrough ? "Follows the bar theme." : "How much of what's behind shows through the menu."}</p>
            </div>
            <Slider label="See-through" theme={DEFAULT_MENU_SETTINGS.seeThrough} value={settings.seeThrough} max={MAX_SEE_THROUGH} step={5} unit="%" onChange={(seeThrough) => change({ seeThrough })} />
          </div>
          <div className="set-row">
            <div>
              <b>Roundness</b>
              <p>{settings.roundness === DEFAULT_MENU_SETTINGS.roundness ? "Follows the bar theme." : "How round the menu's corners are."}</p>
            </div>
            <Slider label="Roundness" theme={DEFAULT_MENU_SETTINGS.roundness} value={settings.roundness} max={MAX_ROUNDNESS} step={2} unit=" px" onChange={(roundness) => change({ roundness })} />
          </div>
          <div className="set-row">
            <div>
              <b>Motion</b>
              <p>{motion.text}</p>
            </div>
            <Segmented<MenuMotion>
              label="Motion"
              size="sm"
              value={settings.motion}
              onChange={(next) => change({ motion: next })}
              options={MOTIONS.map((option) => ({ value: option.value, label: option.label }))}
            />
          </div>
        </section>
      )}
      {settings && (platform !== "linux" || !wayland) && (
        <section className="set-group">
          <div className="set-row">
            <div>
              <b>Hide apps already in front</b>
              <p>{platform === "macos"
                ? "Press an app's key while that app is in front to hide it and go back to the app you used before."
                : "Press an app's key while it's in front to minimise its windows. Press it again to restore them."}</p>
            </div>
            <Switch label="Hide apps already in front" checked={settings.toggleApps ?? true} onChange={(toggleApps) => change({ toggleApps })} />
          </div>
        </section>
      )}
      <section className="set-group">
        <div className="set-row">
          <div>
            <b>Save changes automatically</b>
            <p>Save Leader Cuts edits on their own, or turn this off to review and save them by hand.</p>
          </div>
          <Switch label="Save changes automatically" checked={autosave} onChange={(on) => {
            setMessage(null);
            setAutosave(on).catch((reason: unknown) => setMessage(String(reason)));
          }} />
        </div>
      </section>
      {settings && settings.motion !== "off" && still && <p className="msg warn">Your system asks for less motion, so the menu appears at once.</p>}
      {message && <p className="msg bad" role="alert"><FileText text={message} /></p>}
    </>
  );
}

/** At `theme` the menu follows the bar theme instead of a number. */
function Slider({ label, value, theme, max, step, unit, onChange }: { label: string; value: number; theme: number; max: number; step: number; unit: string; onChange: (value: number) => void }) {
  const follows = value === theme;
  const shown = follows ? "Theme" : `${value}${unit}`;
  return (
    <span className="mset-slider">
      {!follows && <button type="button" className="btn sm" aria-label={`${label}: use the theme's`} onClick={() => onChange(theme)}>Use theme</button>}
      <input
        type="range"
        aria-label={label}
        aria-valuetext={shown}
        min={0}
        max={max}
        step={step}
        value={value}
        style={{ "--p": `${(value / max) * 100}%` } as CSSProperties}
        onChange={(event) => onChange(Number(event.target.value))}
      />
      <output className="mono">{shown}</output>
    </span>
  );
}
