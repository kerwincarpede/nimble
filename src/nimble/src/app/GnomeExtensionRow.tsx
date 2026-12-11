import { useEffect, useRef, useState } from "react";
import FileText from "./FileText";
import { Icon } from "./icons";
import { gnomeExtension, installGnomeExtension, removeGnomeExtension, type GnomeExtensionState } from "./gnomeExtension";

const BAR_VERSION = 3;

function explain(extension: GnomeExtensionState): string {
  switch (extension.state) {
    case "unsupported":
      return `Nimble's GNOME extension supports GNOME ${extension.supported.join(" and ")}. ${extension.shell === null ? "Nimble couldn't tell which GNOME you have" : `You have GNOME ${extension.shell}`}, so Nimble works without it here.`;
    case "notInstalled":
      return "Lets Nimble arrange windows, switch Workspaces, show the Workspace bar, place the leader menu and draw the focus highlight on GNOME. It's installed for your account only.";
    case "updateAvailable":
      return `This Nimble comes with a newer GNOME extension. Update it, then sign out and in again${extension.installed < BAR_VERSION ? " to show the Workspace bar" : ""}.`;
    case "signInNeeded":
      return "Sign out and in again to load the extension. GNOME loads new and updated extensions only at sign-in.";
    case "off":
      return "The extension is installed but turned off. Turn it on here or in GNOME's Extensions app.";
    case "ready":
      return "The extension is on. Turning it off in GNOME's Extensions app, or choosing Remove, puts every window back where it was.";
    default:
      return "";
  }
}

export default function GnomeExtensionRow() {
  const [extension, setExtension] = useState<GnomeExtensionState | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const row = useRef<HTMLDivElement>(null);
  const refocus = useRef(false);
  const running = useRef(false);
  useEffect(() => {
    // GNOME's Extensions app can turn the extension on or off while Settings is open, so check again when Nimble comes back.
    const check = () => {
      if (running.current || document.visibilityState === "hidden") return;
      gnomeExtension()
        .then((next) => { if (!running.current) setExtension(next); })
        .catch(() => { if (!running.current) setExtension(null); });
    };
    check();
    window.addEventListener("focus", check);
    document.addEventListener("visibilitychange", check);
    return () => {
      window.removeEventListener("focus", check);
      document.removeEventListener("visibilitychange", check);
    };
  }, []);
  useEffect(() => {
    if (busy || !refocus.current) return;
    refocus.current = false;
    if (!row.current?.contains(document.activeElement)) row.current?.querySelector<HTMLButtonElement>("button:enabled")?.focus();
  }, [busy, extension]);
  if (!extension || extension.state === "notNeeded") return null;
  const run = (action: () => Promise<GnomeExtensionState>) => {
    refocus.current = true;
    running.current = true;
    setBusy(true);
    setMessage(null);
    action()
      .then(setExtension)
      .catch((e: unknown) => setMessage(String(e)))
      .finally(() => {
        running.current = false;
        setBusy(false);
      });
  };
  const installed = extension.state !== "notInstalled" && extension.state !== "unsupported";
  const install =
    extension.state === "notInstalled" ? "Install" : extension.state === "updateAvailable" ? "Update" : extension.state === "off" ? "Turn on" : null;
  return (
    <div ref={row} className="set-row">
      <div>
        <b>GNOME extension</b>
        <p>{explain(extension)}</p>
        {message && <p className="msg bad" role="alert"><FileText text={message} /></p>}
      </div>
      {extension.state === "ready" && <span className="pill ok"><Icon name="check" />On</span>}
      {extension.state === "unsupported" && <span className="pill warn"><Icon name="warn" />Not supported</span>}
      {extension.state === "signInNeeded" && <span className="pill warn"><Icon name="warn" />Sign in again</span>}
      {install && <button type="button" className="btn sm" aria-label={`${install} the GNOME extension`} disabled={busy} onClick={() => run(installGnomeExtension)}>{install}</button>}
      {installed && <button type="button" className="btn sm" aria-label="Remove the GNOME extension" disabled={busy} onClick={() => run(removeGnomeExtension)}>Remove</button>}
    </div>
  );
}
