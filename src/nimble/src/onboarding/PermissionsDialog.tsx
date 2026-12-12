import { relaunch } from "@tauri-apps/plugin-process";
import { useEffect, useRef, useState } from "react";
import Dialog from "../app/Dialog";
import FileText from "../app/FileText";
import { installGnomeExtension } from "../app/gnomeExtension";
import { Icon } from "../app/icons";
import { useHost } from "../app/platform";
import { runtime } from "../runtime/api";
import { openInFrontNextTime } from "./dismissed";
import type { Need, NeedId } from "./useNeeds";
import "./onboarding.css";

const ROWS: Record<NeedId, { name: string; why: string; act: string }> = {
  accessibility: { name: "Accessibility", why: "Lets Nimble move and resize your windows.", act: "Open System Settings" },
  inputMonitoring: { name: "Input Monitoring", why: "Lets Nimble notice when you tap or hold your leader key.", act: "Open System Settings" },
  extension: { name: "GNOME extension", why: "Lets Nimble move and resize your windows.", act: "Install" },
  shortcuts: { name: "Shortcuts", why: "Your desktop asks before Nimble can use its keys.", act: "" },
};

const COUNT = ["", "one thing", "two things"];

interface Props {
  needs: Need[];
  /** Before any choice: asks for one permission, then Nimble restarts by itself. */
  first?: boolean;
  onCheck: () => Promise<unknown>;
  onClose: () => void;
}

export default function PermissionsDialog({ needs, first, onCheck, onClose }: Props) {
  const { platform } = useHost();
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [restarting, setRestarting] = useState(false);
  const [opened, setOpened] = useState(false);
  const restarted = useRef(false);
  const body = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (document.activeElement === document.body) body.current?.closest('[role="dialog"]')?.querySelector<HTMLElement>("[data-autofocus]")?.focus();
  });
  const left = needs.filter(({ state }) => state === "needed" || state === "waiting" || state === "unavailable");
  const next = needs.find(({ state }) => state === "needed")?.id;
  const signIn = needs.some(({ state }) => state === "signIn");
  const restart = first || needs.some(({ state }) => state === "restart");
  const unseen = first && opened && left.length > 0;
  const who = platform === "macos" ? "macOS" : needs.some(({ id }) => id === "extension") ? "GNOME" : "your desktop";
  const attempt = async (work: () => Promise<unknown>) => {
    if (busy) return;
    setBusy(true);
    setProblem(null);
    try {
      await work();
      await onCheck();
    } catch (error) {
      setProblem(String(error).replace(/^Error: /, ""));
    } finally {
      setBusy(false);
    }
  };
  const allow = (id: NeedId) => attempt(async () => {
    if (id === "extension") await installGnomeExtension();
    else if (id !== "shortcuts") await runtime({ kind: "openPermission", which: id });
    setOpened(true);
  });
  const restartNow = () => attempt(async () => {
    setRestarting(true);
    try {
      await runtime({ kind: "prepareRestart", beforeSetup: !!first });
      openInFrontNextTime(true);
      await relaunch();
    } catch (error) {
      setRestarting(false);
      openInFrontNextTime(false);
      throw error;
    }
  });
  const ready = first && !left.length && !busy;
  useEffect(() => {
    if (!ready || restarted.current) return;
    restarted.current = true;
    void restartNow();
  });
  const later = left.length ? "Not now" : signIn ? "Sign out later" : "Restart later";
  return (
    <Dialog title="Allow Nimble to work" className="allow" top scrimCloses={false} onClose={onClose}
      footer={left.length || signIn || restart ? <>
        <button key={later} type="button" className={left.length ? "btn" : "btn ghost"} data-autofocus={left.length && !next ? true : undefined} onClick={onClose}>{later}</button>
        {(!left.length || unseen) && <button key={signIn ? "sign-out" : "restart"} type="button" className="btn ink" data-autofocus={left.length ? undefined : true} aria-disabled={busy || undefined}
          onClick={() => void (signIn ? attempt(() => runtime({ kind: "signOut" })) : restartNow())}>{signIn ? "Sign out…" : "Restart Nimble"}</button>}
      </> : <button type="button" className="btn ink" data-autofocus onClick={onClose}>Continue</button>}>
      <div ref={body} className="dlg-body">
        <p role="status">{restarting ? `${left.length ? "" : "Everything is allowed. "}Restarting Nimble…`
          : left.length ? first ? `Nimble needs ${ROWS[needs[0].id].name} access before you start.` : `Your choices need ${COUNT[needs.length] ?? `${needs.length} things`} from ${who}.`
          : signIn || restart ? "Everything is allowed. One thing is left." : "Everything is allowed."}</p>
        <ul className="allow-list">{needs.map(({ id, state, reason }) => (
          <li key={id}>
            <span><b>{ROWS[id].name}</b><small>{reason ?? ROWS[id].why}</small></span>
            {state === "allowed" ? <span className="pill ok"><Icon name="check" />Allowed</span>
              : state === "restart" ? <span className="pill warn">Restart needed</span>
                : state === "signIn" ? <span className="pill warn">Sign in again</span>
                  : state === "waiting" ? <span className="pill">Waiting…</span>
                    : state === "unavailable" ? <span className="pill warn"><Icon name="warn" />Not available</span>
                      : <button type="button" className="btn sm" data-autofocus={id === next ? true : undefined} aria-disabled={busy || undefined} aria-label={`${ROWS[id].act} for ${ROWS[id].name}`} onClick={() => void allow(id)}>{ROWS[id].act}</button>}
          </li>
        ))}</ul>
        {problem && <p className="msg bad" role="alert"><FileText text={problem} /></p>}
        {unseen ? <small>Already allowed it, but nothing happened? Choose Restart Nimble.</small>
          : left.length > 0 ? <small>{first ? "Nimble restarts by itself once you allow it, then setup starts." : "This list updates as you allow each one."} You can also do it later in Settings → Permissions.</small>
          : signIn ? <p className="notice info"><span>GNOME loads the extension when you next sign in. Sign out and in again, and setup carries on from here.</span></p>
            : restart && !first && <p className="notice info"><span>macOS starts Input Monitoring when Nimble restarts. Your choices are saved, and setup carries on from here.</span></p>}
      </div>
    </Dialog>
  );
}
