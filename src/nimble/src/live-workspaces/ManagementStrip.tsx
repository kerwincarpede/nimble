import { refusedChords } from "./keyBindings";
import { useEffect, useId, useRef, useState } from "react";
import Dialog from "../app/Dialog";
import Menu from "../app/Menu";
import { useOpenSettings } from "../app/openSettings";
import { useHost } from "../app/platform";
import type { Management, ManagementStatus } from "./api";
import { SHAPES, stripState } from "./managementState";

export default function ManagementStrip({ status, empty, busy, manage, openCode, openKeys, showGuide }: {
  status: ManagementStatus;
  empty: boolean;
  busy: boolean;
  manage: (action: Management) => void;
  openCode: () => void;
  openKeys: () => void;
  showGuide: () => void;
}) {
  const openSettings = useOpenSettings();
  const { compositor } = useHost();
  const [restoring, setRestoring] = useState(false);
  const reasonId = useId();
  const actions = useRef<HTMLDivElement>(null);
  const acted = useRef(false);
  useEffect(() => {
    if (busy || !acted.current) return;
    acted.current = false;
    if (document.activeElement === document.body) actions.current?.querySelector<HTMLButtonElement>("button:enabled")?.focus();
  }, [busy, status]);
  const act = (action: Management) => {
    acted.current = true;
    manage(action);
  };
  const settingsItems = [
    { label: "Show setup guide", onSelect: showGuide },
    { label: "Open configuration", onSelect: openCode },
  ];
  if (status.ownership === "unsupported" && status.access === "gnomeExtension") {
    return (
      <section className="ws-strip" aria-label="Window management">
        <div className="ws-strip-text">
          <strong><span className="ws-muted" aria-hidden="true">○ </span>Window management needs Nimble’s GNOME extension</strong>
          <span className="ws-muted">Install it in Settings, then sign out and in again. Workspaces, keys and spacing set here are kept until then.</span>
        </div>
        <div className="ws-actions">
          <button className="btn ink" type="button" onClick={() => openSettings("permissions")}>Open Permissions</button>
          <Menu label="More window management actions" align="end" items={settingsItems}>More</Menu>
        </div>
      </section>
    );
  }
  if (status.ownership === "unsupported" && compositor) {
    return (
      <section className="ws-strip" aria-label="Window management">
        <div className="ws-strip-text">
          <strong><span className="ws-muted" aria-hidden="true">○ </span>Window management isn’t available on this {compositor.name}</strong>
          <span className="ws-muted">{compositor.reason} Workspaces, keys and spacing set here are kept until then.</span>
        </div>
        <div className="ws-actions"><Menu label="More window management actions" align="end" items={settingsItems}>More</Menu></div>
      </section>
    );
  }
  if (status.ownership === "unsupported") {
    return (
      <section className="ws-strip" aria-label="Window management">
        <div className="ws-strip-text">
          <strong><span className="ws-muted" aria-hidden="true">○ </span>Window management isn’t available here</strong>
          <span className="ws-muted">Workspaces, keys, spacing and events set here are kept for computers where Nimble manages windows.</span>
        </div>
        <div className="ws-actions"><Menu label="More window management actions" align="end" items={settingsItems}>More</Menu></div>
      </section>
    );
  }
  const state = stripState(status, empty, compositor?.name);
  const managing = status.ownership === "manager";
  const fallback = managing && !status.paused && status.workspaceMode !== "recoveryPending" && !!status.workspaceFallbackReason;
  const primary = (() => {
    switch (state.primary) {
      case "enable":
        return <button className="btn ink" type="button" disabled={busy} aria-describedby={busy ? reasonId : undefined} onClick={() => act("enable")}>Turn on</button>;
      case "resume":
        return <button className="btn ink" type="button" disabled={busy} onClick={() => act("resume")}>Resume</button>;
      case "recover":
        return <button className="btn ink" type="button" disabled={busy} onClick={() => act("recover")}>Bring all windows back</button>;
      case "permissions":
        return <>
          <button className="btn ink" type="button" onClick={() => openSettings("permissions")}>Open Permissions</button>
          {!status.enabled && <button className="btn" type="button" disabled aria-describedby={reasonId}>Turn on</button>}
        </>;
      case "code":
        return <button className="btn" type="button" onClick={openCode}>Open configuration</button>;
      default:
        return null;
    }
  })();
  return (
    <section className={`ws-strip ${state.shape}`} aria-label="Window management">
      <div className="ws-strip-text">
        <strong role="status"><span className={state.shape === "on" ? "ws-state" : state.shape === "attention" ? "ws-warn" : "ws-muted"} aria-hidden="true">{SHAPES[state.shape]} </span>{state.heading}</strong>
        <span className="ws-muted" id={reasonId}>{state.primary === "enable" && busy
          ? "Wait for the current change to finish."
          : fallback ? status.workspaceFallbackReason : state.reason}</span>
        {status.shortcutError && managing && <div className="ws-warn">
          <span aria-hidden="true">⚠ </span>{refusedChords(status.shortcutError).length
            ? "Another app holds some keys. Nimble’s other keys still work."
            : "Nimble’s keys are off until this is fixed."} {status.shortcutError} <button type="button" className="ws-link" onClick={openKeys}>Keys</button>
        </div>}
        {status.serviceKeyError && managing && <div className="ws-warn">
          <span aria-hidden="true">⚠ </span>Your service keys are off until this is fixed. Nimble’s other keys still work. {status.serviceKeyError} <button type="button" className="ws-link" onClick={openKeys}>{status.shortcutError ? "Service keys" : "Keys"}</button>
        </div>}
        {status.commandError && <div className="ws-warn">
          <span aria-hidden="true">⚠ </span>The <code>nimble</code> command isn’t available. {status.commandError}
        </div>}
        {status.keyActionError && managing && <div className="ws-warn" role="alert">
          <span aria-hidden="true">⚠ </span>Key action failed. {status.keyActionError}
        </div>}
      </div>
      <div className="ws-actions" ref={actions}>
        {primary}
        {managing && state.primary !== "resume" && <button className="btn" type="button" disabled={busy} onClick={() => act(status.paused ? "resume" : "pause")}>{status.paused ? "Resume" : "Pause"}</button>}
        <Menu label="More window management actions" align="end" items={[
          ...(status.enabled ? [
            { label: "Turn off", disabled: busy, onSelect: () => manage("disable") },
            { label: "Restore positions…", disabled: busy, onSelect: () => setRestoring(true) },
          ] : []),
          { label: "Bring all windows back", disabled: busy, onSelect: () => manage("recover") },
          { ...settingsItems[0], separatorBefore: true },
          settingsItems[1],
        ]}>More</Menu>
      </div>
      {restoring && <Dialog title="Restore positions?" onClose={() => setRestoring(false)} footer={<>
        <button type="button" className="btn ghost" onClick={() => setRestoring(false)}>Cancel</button>
        <button type="button" className="btn ink" data-autofocus onClick={() => { setRestoring(false); manage("restore"); }}>Restore and turn off</button>
      </>}>
        <p>Nimble puts each window back where it was before it first tiled it, then turns management off.</p>
      </Dialog>}
    </section>
  );
}
