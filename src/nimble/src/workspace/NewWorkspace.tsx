import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import Dialog from "../app/Dialog";
import { NameField } from "../app/forms";
import { Icon } from "../app/icons";
import { fileManager, useHost } from "../app/platform";
import { moveRadio } from "../app/radioGroup";
import CaptureWindows from "./CaptureWindows";
import { workspace, type Displays, type OpenWindows, type Profile } from "./api";
import { Adder } from "./AddItem";
import { newAddDraft, typedSomething, type AddDraft } from "./addDraft";
import Arrange, { Canvas } from "./Arrange";
import { healthOf, useHealthChecks } from "./health";
import Items from "./Items";
import { captureItems, recaptureWindows } from "./layouts";
import { Glyph } from "./Plate";
import { COLOURS, GLYPHS, addKinds, appsOf, duplicateName, plural, profileProblem, removeProfileItem, toggleProfileRerun, type AddKind } from "./profile";

export type Start = "start" | "capture" | "blank";

interface Props {
  profiles: Profile[];
  displays: Displays | null;
  deskNames?: string[] | null;
  start?: Start;
  onCreate: (profile: Profile) => void;
  onClose: () => void;
}

const NOT_ADDED: Record<AddKind, string> = { app: "app", folder: "folder", url: "website", command: "command" };
const STEPS = ["Name", "What opens", "Arrange windows"] as const;

function nextColour(profiles: Profile[]): number {
  for (let colour = 1; colour <= 6; colour += 1) if (!profiles.some((profile) => profile.color === colour)) return colour;
  return 3;
}

export default function NewWorkspace({ profiles, displays, deskNames, start = "start", onCreate, onClose }: Props) {
  const { platform } = useHost();
  const ids = useId();
  const [phase, setPhase] = useState<"start" | "capture" | "steps">(start === "blank" ? "steps" : start);
  const [step, setStep] = useState(0);
  const [touched, setTouched] = useState(false);
  const [adding, setAdding] = useState<AddKind | null>(null);
  const kindButtons = useRef(new Map<AddKind, HTMLButtonElement>());
  const [drafts, setDrafts] = useState<Partial<Record<AddKind, AddDraft>>>({});
  const notAdded = (Object.keys(drafts) as AddKind[]).find((kind) => typedSomething(drafts[kind] ?? newAddDraft()));
  const closeAdder = () => {
    const kind = adding;
    setAdding(null);
    if (kind) setDrafts((current) => ({ ...current, [kind]: undefined }));
    if (kind) requestAnimationFrame(() => {
      if (document.activeElement && document.activeElement !== document.body) return;
      kindButtons.current.get(kind)?.focus({ preventScroll: true });
    });
  };
  const [open, setOpen] = useState<OpenWindows | null>(null);
  const [chosen, setChosen] = useState<Set<string>>(new Set());
  const [assignments, setAssignments] = useState(false);
  const [captured, setCaptured] = useState({ chosen: new Set<string>(), assignments: false });
  const [profile, setProfile] = useState<Profile>(() => ({ id: crypto.randomUUID(), name: "", items: [], layouts: [], waylandCommand: null, color: nextColour(profiles), glyph: "ring" }));
  const checks = useHealthChecks(profile.items, platform);

  useEffect(() => {
    if ((phase !== "start" && phase !== "capture") || open !== null) return;
    let current = true;
    workspace({ kind: "openWindows" })
      .then((next) => {
        if (!current) return;
        setOpen(next);
      })
      .catch((reason: unknown) => current && setOpen({ available: false, reason: String(reason), displays: [], windows: [] }));
    return () => {
      current = false;
    };
  }, [phase, open]);

  const [kept, setKept] = useState(false);
  const started = !!profile.name.trim() || profile.items.length > 0 || !!notAdded;
  const keepStarted = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || !started) return;
    event.preventDefault();
    setKept(true);
  };
  const keptNote = kept && started && <span role="status">This Bench isn’t created yet. Choose <b>Close</b> to discard it.</span>;

  const name = profile.name.trim();
  const nameProblem = !name ? "Name this Bench to create it." : duplicateName(profiles, name) ? `Another Bench is already called “${name}”. Choose another name.` : null;
  const problems = [
    nameProblem && { step: 0, text: nameProblem },
    notAdded && { step: 1, text: `Add the ${NOT_ADDED[notAdded]} you started first, or close it.` },
    !profile.items.length && { step: 1, text: "Add something to open first." },
    profile.items.length > 0 && profileProblem({ ...profile, name: name || "x" }) && { step: 1, text: profileProblem({ ...profile, name: name || "x" }) as string },
  ].filter(Boolean) as { step: number; text: string }[];
  const placements = (profile.layouts ?? []).reduce((total, layout) => total + layout.placements.length, 0);
  const setups = (profile.layouts ?? []).filter((layout) => layout.platform === platform).length;
  const summaries = [
    { text: nameProblem ? (name ? "Name already used" : "Needs a name") : name, ok: !nameProblem },
    { text: profile.items.length ? plural(profile.items.length, "thing") : "Nothing yet", ok: profile.items.length > 0 },
    { text: setups ? `${plural(setups, "setup")} · ${plural(placements, "window")}` : "Optional", ok: null },
  ];

  const create = () => {
    if (problems.length) return;
    onCreate({ ...profile, name });
  };

  const back = () => {
    if (phase === "steps" && step > 0) setStep(step - 1);
    else if (phase === "steps" || phase === "capture") setPhase(start === "blank" ? "start" : phase === "steps" && open?.available && chosen.size && profile.items.length ? "capture" : "start");
  };

  if (phase === "start") {
    const count = open?.windows.length ?? 0;
    return (
      <Dialog title="How do you want to start?" eyebrow="New Bench" unfinished={started} onClose={onClose} footer={
        <>
          <span className="why"><Icon name="info" />You can change everything afterwards.</span>
          <button type="button" className="btn ghost" onClick={onClose}>Cancel</button>
        </>
      }>
        <div className="dlg-body enter">
          <div className="starts">
            <button type="button" className="start" data-autofocus onClick={() => setPhase("steps")}>
              <span className="sic"><Icon name="blank" /></span>
              <b>Blank</b>
              <small>Name it, then add what it opens and where windows go.</small>
            </button>
            <button type="button" className="start" onClick={() => setPhase("capture")}>
              <span className="sic"><Icon name="capture" /></span>
              <b>From what's open now</b>
              <small>Keep the apps and window positions you have right now. Nothing to set up by hand.</small>
              <span className="tagrow">
                {open === null ? <span className="tag">Looking…</span> : open.available ? <span className="tag sig">{plural(count, "window")} open</span> : <span className="tag warn">Not available here</span>}
              </span>
            </button>
          </div>
          <p className="start-note">Every start ends in the same three steps, so you can check the name, the list and the windows before you create it.</p>
        </div>
      </Dialog>
    );
  }

  if (phase === "capture") {
    const shown = open?.windows ?? [];
    const preview = open?.available && open.displays.length ? captureItems(open, chosen, platform, assignments) : null;
    const apps = new Set(shown.filter((window) => !window.excluded && chosen.has(window.id)).map((window) => JSON.stringify(window.app))).size;
    return (
      <Dialog title="Keep what you have open" eyebrow="From what's open now" onClose={onClose} scrimCloses={!started} unfinished={started} onKeyDown={keepStarted} footer={
        <>
          <span className="why">{keptNote}</span>
          <button type="button" className="btn" onClick={back}><Icon name="back" />Back</button>
          <button type="button" className="btn ink" disabled={!apps} onClick={() => {
            if (!open) return;
            setProfile(recaptureWindows(profile, open, captured, chosen, platform, assignments));
            setCaptured({ chosen, assignments });
            setPhase("steps");
            setStep(0);
          }}>
            Continue with {plural(apps, "thing")}
          </button>
        </>
      }>
        <div className="dlg-body enter">
          {open === null && <p className="faint"><span className="spin" /> Looking at what's open…</p>}
          {open && !open.available && (
            <div className="chip-note warn">
              <Icon name="warn" />
              <span>
                {open.reason ?? "Nimble can't see the open windows here."}{" "}
                <button type="button" className="link-btn" onClick={() => setPhase("steps")}>Start blank</button>
              </span>
            </div>
          )}
          {open?.available && (
            <>
              <p className="sub" style={{ margin: 0 }}>Tick what this Bench should open. Nimble saves where each window is, for the displays you have now.</p>
              <div className="cap-grid">
                <div><CaptureWindows open={open} chosen={chosen} onChoose={setChosen} assignments={assignments} onAssignments={setAssignments} /></div>
                {preview && preview.layouts[0] && (
                  <Canvas profile={{ ...profile, items: preview.items }} layout={preview.layouts[0]} live={{ platform, displays: open.displays, wayland: false, unavailable: null }} platform={platform} mini />
                )}
              </div>
            </>
          )}
        </div>
      </Dialog>
    );
  }

  return (
    <Dialog
      title={name || "Untitled Bench"}
      eyebrow="New Bench"
      onClose={onClose}
      scrimCloses={!started}
      unfinished={started}
      onKeyDown={keepStarted}
      below={
        <nav className="steptabs" aria-label="Steps">
          {STEPS.map((label, index) => (
            <button key={label} type="button" className={`stab${summaries[index].ok ? " done" : ""}`} aria-current={index === step ? "step" : undefined} onClick={() => setStep(index)}>
              <span className="n">{index + 1}</span>
              <b>{label}</b>
              <small className={summaries[index].ok === true ? "ok" : summaries[index].ok === false && (index !== 0 || touched) ? "bad" : ""}>{summaries[index].text}</small>
            </button>
          ))}
        </nav>
      }
      footer={
        <>
          <span className="why" role="status">
            {problems.length ? <><Icon name="info" />{problems[0].text}</> : <><Icon name="check" />Ready to create</>}
          </span>
          {keptNote}
          {(step > 0 || start !== "blank") && <button type="button" className="btn" onClick={back}><Icon name="back" />Back</button>}
          {step < 2 && <button type="button" className="btn" onClick={() => setStep(step + 1)}>Next<Icon name="chev" /></button>}
          <button type="button" className="btn ink" disabled={problems.length > 0} title={problems[0]?.text} onClick={create}>Create Bench</button>
        </>
      }
    >
      <div className="dlg-body enter" key={step}>
        {step === 0 && (
          <>
            <div>
              <h3>Name your Bench</h3>
              <p className="sub">Use the name you'd say out loud. It shows in the list and in Leader Cuts.</p>
            </div>
            <NameField
              id={`${ids}-name`}
              label="Name"
              value={profile.name}
              placeholder="Client work"
              maxLength={60}
              autoFocus
              data-autofocus
              problem={touched && nameProblem ? nameProblem : null}
              announce
              onChange={(e) => {
                setTouched(true);
                setProfile({ ...profile, name: e.target.value });
              }}
              onKeyDown={(e) => e.key === "Enter" && setStep(1)}
            />
            <div className="field">
              <span className="label" id={`${ids}-colour`}>Colour</span>
              <div className="swatches" role="radiogroup" aria-labelledby={`${ids}-colour`} onKeyDown={moveRadio}>
                {COLOURS.map((colour, index) => (
                  <button key={colour} type="button" className={`swatch c${index + 1}`} role="radio" aria-checked={profile.color === index + 1} tabIndex={profile.color === index + 1 ? 0 : -1} aria-label={colour} onClick={() => setProfile({ ...profile, color: index + 1 })} />
                ))}
              </div>
            </div>
            <div className="field">
              <span className="label" id={`${ids}-mark`}>Mark</span>
              <div className="glyphs" role="radiogroup" aria-labelledby={`${ids}-mark`} onKeyDown={moveRadio}>
                {GLYPHS.map(({ shape, name: label }) => (
                  <button key={shape} type="button" className="glyph-btn" role="radio" aria-checked={(profile.glyph ?? "ring") === shape} tabIndex={(profile.glyph ?? "ring") === shape ? 0 : -1} aria-label={label} onClick={() => setProfile({ ...profile, glyph: shape })}>
                    <Glyph shape={shape} />
                  </button>
                ))}
              </div>
            </div>
          </>
        )}
        {step === 1 && (
          <>
            <div>
              <h3>What should open?</h3>
              <p className="sub">Things open in this order; drag a handle to change it.</p>
            </div>
            <div className="types">
              {addKinds(fileManager(platform)).map(({ kind, label, text, icon }) => (
                <button key={kind} ref={(element) => { if (element) kindButtons.current.set(kind, element); else kindButtons.current.delete(kind); }} type="button" className="type" aria-pressed={adding === kind} onClick={() => { if (adding === kind) closeAdder(); else setAdding(kind); }}>
                  <Icon name={icon} />
                  <b>{label}</b>
                  <small>{text}</small>
                </button>
              ))}
            </div>
            {adding && (
              <div onKeyDown={(event) => {
                if (event.key !== "Escape" || event.defaultPrevented) return;
                event.preventDefault();
                event.stopPropagation();
                closeAdder();
              }}>
                <Adder
                  key={adding}
                  kind={adding}
                  draft={drafts[adding] ?? newAddDraft()}
                  onDraft={(update) => setDrafts((current) => ({ ...current, [adding]: update(current[adding] ?? newAddDraft()) }))}
                  taken={appsOf(profile.items, platform)}
                  onClose={closeAdder}
                  onAdd={(item) => {
                    setProfile({ ...profile, items: [...profile.items, item] });
                    closeAdder();
                  }}
                />
              </div>
            )}
            <Items
              items={profile.items}
              empty="Nothing here yet. Choose App, Folder, Website or Command above to add the first thing."
              health={(item) => healthOf(item, platform, checks.installed)}
              rerunOnSwitch={profile.rerunOnSwitch}
              onChange={(items) => setProfile({ ...profile, items })}
              onToggleRerun={(itemId, enabled) => setProfile(toggleProfileRerun(profile, itemId, enabled))}
              onRemove={(item) => {
                setProfile(removeProfileItem(profile, item.id));
                if (profile.items.length > 1) return;
                const type = item.targets[platform].type;
                const kind: AddKind = type === "urls" ? "url" : type === "unavailable" ? "app" : type;
                requestAnimationFrame(() => kindButtons.current.get(kind)?.focus({ preventScroll: true }));
              }}
            />
          </>
        )}
        {step === 2 && <Arrange profile={profile} displays={displays} deskNames={deskNames} onChange={setProfile} />}
      </div>
    </Dialog>
  );
}
