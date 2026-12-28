import type { RowId } from "@/api/node-id";
import { invoke } from "./gesture";
import type { Verdict } from "@/api/verdict";

/** What happens to a scoped item once its Time Scope has fully passed unfinished. `keep` is
 * **Keep Overdue** — it stays live, its default due is its Time Scope, and so it is flagged Overdue
 * once that passes; `archive` lapses it Missed, with no default due. */
export type OnScopeExit = "archive" | "keep";

/** An item's window position relative to "now" (never persisted). Independent of resolution —
 * unscoped items are always "active". */
export type Timing = "pending" | "active" | "lapsed";

/** Only meaningful once `Timing` is "lapsed": how the lapse settled the item. An unfinished Keep
 * Overdue item has none — it is flagged `overdue` instead, which is not a Resolution. */
export type Resolution = "completed" | "missed";

/** An item's effective archived/frozen/live state. "frozen" is Goal/Project-only and "backlog"
 * Task-only; both lose to "archived" when a lapsed window forces it. */
export type Archival = "live" | "frozen" | "backlog" | "archived";

/** One Task/Goal/Commitment's derived lifecycle state, keyed by node reference.
 *
 * `resolution` is present only for a Task or Goal whose `timing` is "lapsed"; `verdict` only for
 * a Commitment, whose Resolution axis it replaces. `archival_conflict` is true when a
 * manually-set Frozen status, or a Task's stored Backlog, was overridden because `resolution`
 * forced `archival` to "archived" — a Commitment never has one, since nothing on it is manually
 * archived. */
export interface ItemLifecycle {
  /** The row's kind. `"flow"` is a Habit's own node, sent only when it inherits an archive. */
  node_type: string;
  /** The row: a stored one's integer, or a derived one's UUID. */
  node_id: RowId;
  timing: Timing;
  resolution?: Resolution;
  /** The **Overdue** flag: unfinished, not effectively archived, and past the end of its due.
   * Sent only when set. */
  overdue?: boolean;
  verdict?: Verdict;
  archival: Archival;
  archival_conflict: boolean;
  /** Where a Task's **own** Plan stands at the same instant — present only for a Task that has a
   * Plan; absent for an unplanned Task, a Goal and a Commitment. */
  plan_timing?: Timing;
}

/**
 * Derives the lifecycle (Timing/Resolution/effective Archival, or Timing/Verdict/Archival for a
 * Commitment) of every Task, Goal and Commitment at `now` (a local wall-clock datetime, ISO
 * `YYYY-MM-DDTHH:MM:SS`). Pure — nothing is persisted.
 */
export async function deriveScopeLifecycles(now: string): Promise<ItemLifecycle[]> {
  return invoke<ItemLifecycle[]>("derive_scope_lifecycles", { now });
}
