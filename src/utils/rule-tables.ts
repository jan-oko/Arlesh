import type { RuleTables, StatusCycleCase, TakeOutLanding } from "@/api/rules";
import type { TaskStatus } from "@/api/tasks";
import type { Verdict } from "@/api/verdict";
import type { NodeKind } from "@/utils/tree-layout";

/**
 * The rules that never change while the app runs, as Rust answers them (`rule_tables`): which kinds
 * may hold which, where taken-out work lands, and where one step of a status or verdict lands. They are loaded once, before the first render
 * (`main.tsx`, through `loadRuleTables`), so a pointer move over a drop target asks a table, never the network.
 */
let tables: RuleTables | null = null;

/** Installs the tables Rust served (`loadRuleTables` in `src/api/rules.ts`), or `null` for none. */
export function setRuleTables(loaded: RuleTables | null): void {
  tables = loaded;
}

function loaded(): RuleTables {
  if (tables === null) throw new Error("the rule tables were read before they were loaded");
  return tables;
}

/** Whether a node of kind `child` may hang directly under one of kind `parent`
 * (`nodes::rules::parenting::may_parent`). */
export function mayParent(child: NodeKind, parent: NodeKind): boolean {
  const column = loaded().parenting.find((entry) => entry.child === child);
  return column !== undefined && column.parents.includes(parent);
}

/** Where work taken out of a scope lands (`tasks::rules::plan::take_out`). */
export function takeOutLanding(split: boolean, hasParent: boolean): TakeOutLanding {
  const found = loaded().takeOut.find((entry) => entry.split === split && entry.hasParent === hasParent);
  if (found === undefined) throw new Error("the take-out table has no row for this case");
  return found.lands;
}

/**
 * The status one step of the cycle would write on the Task `of` describes, or `null` when it would
 * be refused (`tasks::rules::gestures::status_after`).
 */
export function statusCycleLands(of: Omit<StatusCycleCase, "lands">): TaskStatus | null {
  const found = loaded().statusCycle.find((entry) =>
    entry.current.kind === of.current.kind && entry.current.status === of.current.status
    && entry.floor === of.floor && entry.open === of.open && entry.compound === of.compound);
  if (found === undefined) throw new Error("the status-cycle table has no row for this case");
  return found.lands;
}

/** The verdict one step of the cycle leaves (`tasks::rules::gestures::verdict_after`). */
export function verdictCycleNext(current: Verdict): Verdict {
  const found = loaded().verdictCycle.find((entry) => entry.current === current);
  if (found === undefined) throw new Error("the verdict-cycle table has no row for this case");
  return found.next;
}
