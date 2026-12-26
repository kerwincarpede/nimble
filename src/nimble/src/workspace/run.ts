import type { Activation, ItemProgress } from "./api";
import { EXCLUDED_LABEL } from "./rules";

export type Tone = "" | "opening" | "ok" | "hand" | "fail" | "skip";

export function itemState(item: ItemProgress, restore: boolean): { tone: Tone; text: string } {
  const placed = item.placements?.find((placement) => placement.state !== "skipped");
  const skipped = item.placements?.find((placement) => placement.state === "skipped");
  const where = placed
    ? placed.state === "fallback"
      ? " · on another display"
      : placed.state === "unjoined"
        ? ` · ${placed.note}`
      : placed.state === "preserved"
        ? " · kept in place"
        : ` · ${placed.message.replace(/^Window restored on (.*)\.$/, "placed on $1")}`
    : "";
  const slotWarn = !restore && skipped ? ` · ${skipped.message}` : "";
  const excluded = !placed && skipped?.message === EXCLUDED_LABEL;
  if (excluded && ["completed", "reused", "alreadyRequested", "handedOff"].includes(item.result.state)) {
    return { tone: "skip", text: restore ? EXCLUDED_LABEL : `✓ Opened · ${EXCLUDED_LABEL}` };
  }
  switch (item.result.state) {
    case "pending":
      return { tone: "", text: "Waiting" };
    case "running":
      return { tone: "opening", text: restore ? "Placing…" : "Opening…" };
    case "completed":
      return { tone: "ok", text: restore ? `✓ Placed${where.replace(" · placed", "")}` : `✓ Opened${where}` };
    case "reused":
      return { tone: skipped ? "skip" : "ok", text: `✓ Already running${where}${slotWarn}` };
    case "alreadyRequested":
      return { tone: skipped ? "skip" : "ok", text: `✓ Already opening${where}${slotWarn}` };
    case "handedOff":
      if (placed && !skipped) return { tone: "ok", text: `✓ Opened${where}` };
      return { tone: skipped ? "skip" : "hand", text: `↗ Handed to the system${where}${slotWarn}` };
    case "skipped":
      return { tone: "skip", text: "Skipped · stays as is" };
    case "unavailable":
      return {
        tone: "skip",
        text: restore && skipped
          ? (excluded ? EXCLUDED_LABEL : `! ${skipped.message}`)
          : "Skipped · not set up here",
      };
    case "cancelled":
      return { tone: "skip", text: "Skipped" };
    case "failed":
      return { tone: "fail", text: `! Failed · ${item.result.reason}` };
  }
}

export function settledCount(activation: Activation): number {
  return activation.items.filter(({ result }) => result.state !== "pending" && result.state !== "running").length;
}

export function failuresOf(profileId: string, lastRun: Activation | null): Map<string, string> {
  if (lastRun?.profileId !== profileId) return new Map(Object.entries(lastRun?.earlierFailures?.[profileId] ?? {}));
  return new Map(lastRun.items.flatMap(({ id, result }) => result.state === "failed" ? [[id, result.reason] as const] : []));
}

export function isRunning({ state }: Activation): boolean {
  return state === "running" || state === "cancelling";
}

function hasProblem({ items, layout }: Activation): boolean {
  return (!!layout && layout.state !== "restored") || items.some(({ result, placements }) =>
    result.state === "failed" || result.state === "unavailable"
    || (result.state !== "cancelled" && placements?.some(({ state }) => state === "skipped")));
}

export function needsRunPanel(activation: Activation): boolean {
  return !activation.inBar || (!isRunning(activation) && hasProblem(activation));
}

const PROPER_START = /^(?:[A-Z][A-Z0-9]|(?:Accessibility|Hyprland|KDE|KWin|Nimble|Sway|Wayland|Windows)\b)/;

function lowerStart(reason: string): string {
  return PROPER_START.test(reason) ? reason : `${reason.charAt(0).toLowerCase()}${reason.slice(1)}`;
}

function unplaced(activation: Activation): string | null {
  const reasons = activation.items.flatMap((item) => {
    const skipped = item.placements?.find((placement) => placement.state === "skipped");
    if (!skipped || item.result.state === "failed" || item.result.state === "cancelled") return [];
    const reason = skipped.message === EXCLUDED_LABEL ? "excluded." : skipped.message.startsWith("No window is titled") ? skipped.message : skipped.message.replace(/([.!?])\s.*$/s, "$1");
    return [`${item.label} wasn't placed: ${lowerStart(reason)}`];
  });
  if (!reasons.length) return null;
  return reasons.length > 2 ? `${reasons.slice(0, 2).join(" ")} ${reasons.length - 2} more in Step results.` : reasons.join(" ");
}

export function runSummary(activation: Activation): { text: string; bad: boolean } {
  const total = activation.items.length;
  const opened = activation.items.filter(({ result }) => ["completed", "reused", "handedOff", "alreadyRequested"].includes(result.state)).length;
  const failed = activation.items.filter(({ result }) => result.state === "failed").length;
  const skipped = activation.items.filter(({ result }) => result.state === "cancelled" || result.state === "unavailable" || result.state === "skipped").length;
  if (activation.state === "cancelled") {
    if (activation.mode === "restore") return { text: `Cancelled · ${opened} placed, ${skipped} skipped.`, bad: true };
    return { text: `Cancelled · ${opened} opened, ${skipped} skipped. Anything already open stays open.`, bad: true };
  }
  if (activation.mode === "restore") {
    const layout = activation.layout;
    return { text: layout ? [layout.message, unplaced(activation)].filter(Boolean).join(" ") : `${activation.profileName}'s windows are in place`, bad: !!layout && layout.state !== "restored" };
  }
  const doneCount = activation.mode === "switch" ? opened + activation.items.filter(({ result }) => result.state === "skipped").length : opened;
  const parts = [`${activation.profileName} is ready · ${doneCount} of ${total}`];
  if (failed) parts.push(`${failed} problem${failed === 1 ? "" : "s"}`);
  const unavailableCount = activation.items.filter(({ result }) => result.state === "cancelled" || result.state === "unavailable").length;
  const reportedSkipped = activation.mode === "switch" ? unavailableCount : skipped;
  if (reportedSkipped) parts.push(`${reportedSkipped} skipped`);
  const layoutIssue = activation.layout && activation.layout.state !== "restored" ? [activation.layout.message, unplaced(activation)].filter(Boolean).join(" ") : null;
  const displayNote = activation.items.some(({ placements }) => placements?.some(({ state }) => state === "fallback"))
    && activation.layout?.state === "restored" ? activation.layout.message : null;
  return { text: [parts.join(" · "), layoutIssue ?? displayNote].filter(Boolean).join(". "), bad: failed > 0 || !!layoutIssue };
}

