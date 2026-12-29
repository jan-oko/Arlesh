import "@testing-library/jest-dom";

// The app always boots with a tab strip, and every per-tab store is read through the active tab.
// Loading the strip here gives each suite the same single default tab a fresh launch has, so a
// test can address the active tab directly (`useViewStore.setState(…)`) exactly as before tabs.
import "@/stores/use-tabs-store";

// The rule tables Rust serves at start (`rule_tables`), loaded from the conformance corpora that
// write the same tables down: no Tauri backend runs in a test.
import parentingCorpus from "@conformance/parenting.json";
import planCorpus from "@conformance/plan-triage.json";
import cycleCorpus from "@conformance/status-cycle.json";
import type { OrdinaryStatus, TaskStatus } from "@/api/tasks";
import type { Verdict } from "@/api/verdict";
import { setRuleTables } from "@/utils/rule-tables";
import type { RuleTables } from "@/api/rules";
import type { NodeKind } from "@/utils/tree-layout";

// Only type imports from the app here: a test's own `vi.mock` of a module must still be the first to
// load it, and the setup file runs before it.
const parents: Record<string, readonly string[]> = parentingCorpus.parents;
const kinds: readonly string[] = parentingCorpus.kinds;
/** Whether `value` is one of the corpus's kinds: the corpus is what names them. */
function isCorpusKind(value: string): value is NodeKind {
  return kinds.includes(value);
}
const ORDINARY: readonly OrdinaryStatus[] = ["todo", "in_progress", "started", "done"];
const STATUSES: readonly TaskStatus[] = [
  ...ORDINARY.map((status): TaskStatus => ({ kind: "ordinary", status })),
  ...(["todo", "on_agent", "review", "doing", "done"] as const).map((status): TaskStatus => ({ kind: "agentic", status })),
];
const VERDICTS: readonly Verdict[] = ["unresolved", "kept", "broken"];
/** The member of `all` the corpus names: a spelling that is none of them fails the whole run. */
function named<T>(all: readonly T[], matches: (value: T) => boolean): T {
  const found = all.find(matches);
  if (found === undefined) throw new Error("the corpus names a value the app has no spelling for");
  return found;
}
const statusOf = (wire: { kind: string; status: string }) =>
  named(STATUSES, (status) => status.kind === wire.kind && status.status === wire.status);

setRuleTables({
  statusCycle: cycleCorpus.statusCycle.map((row) => ({
    current: statusOf(row.current),
    floor: named(ORDINARY, (floor) => floor === row.floor),
    open: row.open, compound: row.compound,
    lands: row.lands === null ? null : statusOf(row.lands),
  })),
  verdictCycle: cycleCorpus.verdictCycle.map((row) => ({
    current: named(VERDICTS, (verdict) => verdict === row.current),
    next: named(VERDICTS, (verdict) => verdict === row.next),
  })),
  parenting: kinds.filter(isCorpusKind).map((child) => ({
    child,
    parents: kinds.filter(isCorpusKind).filter((parent) => parents[child]?.includes(parent) === true),
  })),
  takeOut: planCorpus.takeOut.map((row): RuleTables["takeOut"][number] => ({
    split: row.split, hasParent: row.hasParent,
    lands: row.lands === "filled" || row.lands === "parent" ? row.lands : "clear",
  })),
});

// jsdom implements no layout, and with it no `ResizeObserver` — which the top bar's breadcrumb
// observes to re-measure when the bar changes width. A stub that never reports a change is the
// honest jsdom equivalent: nothing resizes unless a test installs an observer it can drive.
class NoopResizeObserver implements ResizeObserver {
  observe(): void {}
  unobserve(): void {}
  disconnect(): void {}
}
globalThis.ResizeObserver = NoopResizeObserver;
