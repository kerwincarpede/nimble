import { relaunch } from "@tauri-apps/plugin-process";
import { useEffect, useRef, useState } from "react";
import Dialog from "../app/Dialog";
import FileText from "../app/FileText";
import { installGnomeExtension } from "../app/gnomeExtension";
import { Icon } from "../app/icons";
import { useHost } from "../app/platform";
import { runtime } from "../runtime/api";
import type { Need, NeedId } from "./useNeeds";
import "./onboarding.css";

const ROWS: Record<NeedId, { name: string; why: string; act: string }> = {
  accessibility: { name: "Accessibility", why: "Lets Nimble move and resize your windows.", act: "Open System Settings" },
  inputMonitoring: { name: "Input Monitoring", why: "Lets Nimble notice when you tap or hold your leader key.", act: "Open System Settings" },
  extension: { name: "GNOME extension", why: "Lets Nimble move and resize your windows.", act: "Install" },
  shortcuts: { name: "Shortcuts", why: "Your desktop asks before Nimble can use its keys.", act: "" },
};

const COUNT = ["", "one thing", "two things"];

export default function PermissionsDialog({ needs, onCheck, onClose }: { needs: Need[]; onCheck: () => Promise<unknown>; onClose: () => void }) {
  const { platform } = useHost();
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const body = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (document.activeElement === document.body) body.current?.closest('[role="dialog"]')?.querySelector<HTMLElement>("[data-autofocus]")?.focus();
  });
  const left = needs.filter(({ state }) => state === "needed" || state === "waiting" || state === "unavailable");
  const next = needs.find(({ state }) => state === "needed")?.id;
  const signIn = needs.some(({ state }) => state === "signIn");
  const restart = needs.some(({ state }) => state === "restart");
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
  });
  const restartNow = () => attempt(async () => {
    await runtime({ kind: "prepareRestart" });
    await relaunch();
  });
  const later = left.length ? "Not now" : signIn ? "Sign out later" : "Restart later";
  return (
    <Dialog title="Allow Nimble to work" className="allow" top scrimCloses={false} onClose={onClose}
      footer={left.length || signIn || restart ? <>
        <button key={later} type="button" className={left.length ? "btn" : "btn ghost"} data-autofocus={left.length && !next ? true : undefined} onClick={onClose}>{later}</button>
        {!left.length && <button key={signIn ? "sign-out" : "restart"} type="button" className="btn ink" data-autofocus aria-disabled={busy || undefined}
          onClick={() => void (signIn ? attempt(() => runtime({ kind: "signOut" })) : restartNow())}>{signIn ? "Sign out…" : "Restart Nimble"}</button>}
      </> : <button type="button" className="btn ink" data-autofocus onClick={onClose}>Continue</button>}>
      <div ref={body} className="dlg-body">
        <p role="status">{left.length ? `Your choices need ${COUNT[needs.length] ?? `${needs.length} things`} from ${who}.`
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
        {left.length > 0 ? <small>This list updates as you allow each one. You can also do it later in Settings → Permissions.</small>
          : signIn ? <p className="notice info"><span>GNOME loads the extension when you next sign in. Sign out and in again, and setup carries on from here.</span></p>
            : restart && <p className="notice info"><span>macOS starts Input Monitoring when Nimble restarts. Your choices are saved, and setup carries on from here.</span></p>}
      </div>
    </Dialog>
  );
}
