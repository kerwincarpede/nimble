import { useCallback, useEffect, useRef, useState } from "react";
import { gnomeExtension, type GnomeExtensionState } from "../app/gnomeExtension";
import { useHost, waylandKeys } from "../app/platform";
import { leader } from "../leader/api";
import type { LeaderStatus } from "../leader/types";
import { liveWorkspaces, type ManagementStatus } from "../live-workspaces/api";
import { HYPER, type StyleChoice } from "../live-workspaces/keyStyles";
import { runtime } from "../runtime/api";
import type { Permissions, Platform } from "../runtime/types";

export type NeedId = "accessibility" | "inputMonitoring" | "extension" | "shortcuts";
export type NeedState = "needed" | "waiting" | "restart" | "signIn" | "allowed" | "unavailable";

export interface Need {
  id: NeedId;
  state: NeedState;
  reason?: string;
}

export interface Wants extends StyleChoice {
  tile: boolean;
  trigger: { key: string; mode: string } | null;
}

export interface Granted {
  permissions: Permissions | null;
  extension: GnomeExtensionState | null;
  leader: LeaderStatus | null;
  status: ManagementStatus | null;
  settled: boolean;
}

export function neededFor(wants: Wants, { platform, portal, gnome }: { platform: Platform; portal: boolean; gnome: boolean }): NeedId[] {
  const moves = wants.tile || wants.style === "snap";
  const listens = wants.trigger?.mode === "tap" || wants.trigger?.mode === "hold" || (wants.style !== "none" && wants.modifier === HYPER);
  if (platform === "macos") return [...(moves || listens ? ["accessibility" as const] : []), ...(listens ? ["inputMonitoring" as const] : [])];
  if (!portal) return [];
  return [...(gnome && moves ? ["extension" as const] : []), ...(wants.trigger?.key || wants.style !== "none" ? ["shortcuts" as const] : [])];
}

export function stateOf(id: NeedId, { permissions, extension, leader, status, settled }: Granted): Pick<Need, "state" | "reason"> {
  switch (id) {
    case "accessibility":
      return { state: permissions && permissions.accessibility !== "needed" ? "allowed" : "needed" };
    case "inputMonitoring":
      if (!permissions || permissions.inputMonitoring === "needed") return { state: "needed" };
      if (permissions.inputMonitoring === "notNeeded" || leader?.nativeInput) return { state: "allowed" };
      return { state: settled && permissions.accessibility !== "needed" ? "restart" : "waiting" };
    case "extension":
      if (extension?.state === "ready" || extension?.state === "notNeeded") return { state: "allowed" };
      if (extension?.state === "signInNeeded") return { state: "signIn" };
      if (extension?.state === "unsupported") return { state: "unavailable", reason: "Nimble’s extension doesn’t support this version of GNOME." };
      return { state: "needed" };
    case "shortcuts":
      if (leader?.portal.state === "unavailable") return { state: "unavailable", reason: leader.portal.reason };
      if (status?.shortcutError) return { state: "unavailable", reason: status.shortcutError };
      return { state: leader?.portal.state === "pending" ? "waiting" : "allowed" };
  }
}

const CHECK_EVERY_MS = 1500;

const quiet = <T,>(promise: Promise<T>) => promise.catch(() => null);

async function readGranted(platform: Platform, portal: boolean): Promise<Omit<Granted, "settled">> {
  const asks = platform === "linux" && portal;
  const [permissions, extension, leaderStatus, status] = await Promise.all([
    platform === "macos" ? quiet(runtime({ kind: "permissions" })) : null,
    asks ? quiet(gnomeExtension()) : null,
    quiet(leader({ kind: "status" })),
    asks ? quiet(liveWorkspaces({ kind: "status" })) : null,
  ]);
  return { permissions, extension, leader: leaderStatus, status };
}

function needsFrom(wants: Wants, granted: Granted, platform: Platform, portal: boolean): Need[] {
  const gnome = !!granted.extension && granted.extension.state !== "notNeeded";
  return neededFor(wants, { platform, portal, gnome }).map((id): Need => ({ id, ...stateOf(id, granted) }));
}

export function unmet(needs: Need[]): boolean {
  return needs.some(({ id, state }) => (state === "waiting" ? id === "shortcuts" : state !== "allowed"));
}

function useRegularCheck(check: () => Promise<unknown>, active: boolean) {
  useEffect(() => {
    if (!active) return;
    const now = () => void check();
    now();
    window.addEventListener("focus", now);
    const timer = window.setInterval(now, CHECK_EVERY_MS);
    return () => {
      window.removeEventListener("focus", now);
      window.clearInterval(timer);
    };
  }, [active, check]);
}

/** The one permission to ask a Mac for before anything is chosen. macOS counts Input Monitoring as allowed once
 * Accessibility is, so it is asked for only when Accessibility is there without it. */
export function useMacAccess(active: boolean) {
  const [access, setAccess] = useState<{ asks: "accessibility" | "inputMonitoring" | null; missing: boolean }>({ asks: null, missing: false });
  const check = useCallback(async () => {
    const permissions = await quiet(runtime({ kind: "permissions" }));
    if (!permissions) return;
    setAccess(({ asks: asked }) => {
      const asks = asked ?? (["accessibility", "inputMonitoring"] as const).find((id) => permissions[id] === "needed") ?? null;
      return { asks, missing: !!asks && permissions[asks] === "needed" };
    });
  }, []);
  useRegularCheck(check, active);
  const needs: Need[] = access.asks ? [{ id: access.asks, state: access.missing ? "needed" : "allowed" }] : [];
  return { needs, missing: access.missing, check };
}

export function useNeeds(wants: Wants | null, active = true) {
  const host = useHost();
  const { platform } = host;
  const portal: boolean = waylandKeys(host);
  const [granted, setGranted] = useState<Granted>({ permissions: null, extension: null, leader: null, status: null, settled: false });
  const [checked, setChecked] = useState(false);
  const listeningSince = useRef(0);
  const check = useCallback(async () => {
    const next = await readGranted(platform, portal);
    const stalled = next.permissions?.inputMonitoring === "allowed" && !next.leader?.nativeInput;
    listeningSince.current = stalled ? listeningSince.current + 1 : 0;
    const granted = { ...next, settled: listeningSince.current > 2 };
    setGranted(granted);
    setChecked(true);
    return (wants: Wants) => needsFrom(wants, granted, platform, portal);
  }, [platform, portal]);
  useRegularCheck(check, active);
  const needs = wants && checked ? needsFrom(wants, granted, platform, portal) : [];
  return { needs, checked, check };
}
