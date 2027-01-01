import type { BarWorkspace } from "./api";

export interface WorkspaceSlot {
  workspace: BarWorkspace;
  number: string;
  current: boolean;
  showingElsewhere: boolean;
}

export function workspaceSlots(rows: BarWorkspace[], displayId: string): WorkspaceSlot[] {
  return rows.map((workspace, index) => ({
    workspace,
    number: workspace.label ?? String(index + 1),
    current: workspace.showing && workspace.displayId === displayId,
    showingElsewhere: workspace.showing && workspace.displayId !== displayId,
  }));
}

export function sameSlot(previous: WorkspaceSlot, next: WorkspaceSlot): boolean {
  return previous.workspace === next.workspace
    && previous.number === next.number
    && previous.current === next.current
    && previous.showingElsewhere === next.showingElsewhere;
}

export function splitSlots<T>(slots: T[], notched: boolean): [T[], T[]] {
  if (!notched) return [slots, []];
  const midpoint = Math.ceil(slots.length / 2);
  return [slots.slice(0, midpoint), slots.slice(midpoint)];
}

export const SLOT_LIMIT = 10;

export function limitSlots(slots: WorkspaceSlot[], limit = SLOT_LIMIT): WorkspaceSlot[] {
  if (slots.length <= limit) return slots;
  const byPriority = [
    ...slots.filter((slot) => slot.current),
    ...slots.filter((slot) => slot.showingElsewhere),
    ...slots.filter((slot) => !slot.current && !slot.showingElsewhere),
  ];
  const visible = new Set(byPriority.slice(0, limit - 1));
  return slots.filter((slot) => visible.has(slot));
}

/** How far smooth scrolling travels, in pixels, for one Workspace. */
export const WHEEL_STEP_PX = 60;
const WHEEL_REST_MS = 400;
const LINE_PX = 20;

export interface WheelTravel {
  travelled: number;
  at: number;
}

/**
 * Turns one wheel event into Workspace steps, positive for the next one: one
 * per notch of a wheel, or one per {@link WHEEL_STEP_PX} of smooth scrolling.
 * Down or right is next. A change of direction or a rest starts over.
 */
export function wheelSteps(travel: WheelTravel, event: { deltaX: number; deltaY: number; deltaMode: number }, now: number, clicks = false): number {
  const across = Math.abs(event.deltaX) > Math.abs(event.deltaY);
  const raw = across ? event.deltaX : event.deltaY;
  if (raw === 0) return 0;
  const notch = event.deltaMode === 0 ? raw / WHEEL_STEP_PX : event.deltaMode === 1 ? raw * LINE_PX / WHEEL_STEP_PX : Math.sign(raw);
  const rested = now - travel.at > WHEEL_REST_MS;
  travel.at = now;
  // A wheel that clicks sends a notch or more at a time: one step each.
  if (clicks || Math.abs(notch) >= 1) {
    travel.travelled = 0;
    return Math.sign(notch);
  }
  if (rested || Math.sign(travel.travelled) !== Math.sign(notch)) travel.travelled = 0;
  travel.travelled += notch;
  const steps = Math.trunc(travel.travelled) + 0;
  travel.travelled -= steps;
  return steps;
}

export function linuxNotch(event: object): boolean {
  const { wheelDeltaX = 0, wheelDeltaY = 0 } = event as { wheelDeltaX?: number; wheelDeltaY?: number };
  const turned = wheelDeltaY || wheelDeltaX;
  return turned !== 0 && turned % 120 === 0;
}

export const LATE_WHEEL_MS = 150;

export function missedNotch(travel: WheelTravel, now: number): number {
  const step = now - travel.at <= LATE_WHEEL_MS ? Math.sign(travel.travelled) : 0;
  travel.travelled = 0;
  return step;
}

/** The Workspace a number of steps from the current one among a display's own slots, stopping at the ends. */
export function steppedWorkspace(slots: WorkspaceSlot[], steps: number): string | null {
  if (steps === 0 || slots.length === 0) return null;
  const from = slots.findIndex((slot) => slot.current);
  const start = from < 0 ? (steps > 0 ? -1 : slots.length) : from;
  const to = Math.min(slots.length - 1, Math.max(0, start + steps));
  return to === from ? null : slots[to].workspace.name;
}
