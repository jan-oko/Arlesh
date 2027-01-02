import type { UnlistenFn } from "@tauri-apps/api/event";
import { invokeOutsideGesture } from "@/api/gesture";
import { listenHere, unsubscribed } from "@/api/board";

/**
 * A change that is stuck while saving (docs/spec/client-mode.md): the backend watches its own write
 * queue and says which changes are not saved. A Client of a server only.
 */

/** The backend's event names. Must match the Tauri command module `stuck`. */
const STUCK_CHANGES = "stuck-changes";
const QUIT_ASKED = "stuck-quit-asked";

/** One change that is not saved. */
export interface StuckChange {
  /** What kind of change: `src/utils/change-names.ts` names it. */
  name: string;
  /** How many nodes it changes. */
  count: number;
  /** The node it changes, when it is of one. */
  node: string | null;
  /** The title it gives that node, when it names one. */
  title: string | null;
  /** For the stuck change, how long it has been running; `null` for the others. */
  stuck_secs: number | null;
  /** Sent to the server with no answer: it may have been saved. */
  maybe_saved: boolean;
}

/** What the backend says of the warning: it is up while `changes` is not empty. */
export interface StuckReport {
  /** Orders the tellings of one run. */
  version: number;
  changes: StuckChange[];
  /** Set once, when a warning ends with everything saved. */
  saved: number | null;
}

/** What the last restart lost. */
export interface RestartNote {
  lost: number;
  maybe_saved: number;
}

function isStuckChange(value: unknown): value is StuckChange {
  if (typeof value !== "object" || value === null) return false;
  return typeof Reflect.get(value, "name") === "string" && typeof Reflect.get(value, "count") === "number"
    && typeof Reflect.get(value, "maybe_saved") === "boolean";
}

/** Whether `value` is a {@link StuckReport}, as the backend sends it. */
export function isStuckReport(value: unknown): value is StuckReport {
  if (typeof value !== "object" || value === null) return false;
  const changes: unknown = Reflect.get(value, "changes");
  return typeof Reflect.get(value, "version") === "number" && Array.isArray(changes) && changes.every(isStuckChange);
}

function isRestartNote(value: unknown): value is RestartNote {
  if (typeof value !== "object" || value === null) return false;
  return typeof Reflect.get(value, "lost") === "number" && typeof Reflect.get(value, "maybe_saved") === "number";
}

/** The warning as it stands, or `null` when the app keeps no Replica or the call failed. */
export async function stuckChanges(): Promise<StuckReport | null> {
  try {
    const report = await invokeOutsideGesture<unknown>("stuck_changes");
    return isStuckReport(report) ? report : null;
  } catch {
    return null;
  }
}

/** Calls `handler` with every `stuck-changes` event; resolves to the unsubscribe. */
export async function listenStuckChanges(handler: (report: StuckReport) => void): Promise<UnlistenFn> {
  return listenHere<unknown>(STUCK_CHANGES, (event) => {
    if (isStuckReport(event.payload)) handler(event.payload);
  }).catch(() => unsubscribed);
}

/** Calls `handler` when this window is asked to confirm a quit; resolves to the unsubscribe. */
export async function listenQuitAsked(handler: () => void): Promise<UnlistenFn> {
  return listenHere<unknown>(QUIT_ASKED, () => handler()).catch(() => unsubscribed);
}

/** Restarts the app, losing what is not saved. */
export async function restartLosingChanges(): Promise<void> {
  await invokeOutsideGesture<null>("restart_losing_changes");
}

/** Quits the app, losing what is not saved. */
export async function quitLosingChanges(): Promise<void> {
  await invokeOutsideGesture<null>("quit_losing_changes");
}

/** What the last restart lost, once: the backend forgets it when asked. */
export async function takeRestartNote(): Promise<RestartNote | null> {
  try {
    const note = await invokeOutsideGesture<unknown>("take_restart_note");
    return isRestartNote(note) ? note : null;
  } catch {
    return null;
  }
}
