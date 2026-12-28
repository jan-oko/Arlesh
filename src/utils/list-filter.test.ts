import { describe, it, expect } from "vitest";
import { occurrenceRow } from "@/test/occurrence";
import {
  matchesPillGroup, deriveScopeStateTokens, filterTaskList, filterTaskListWithFocus, filterCommitmentList, filterExpectationList,
  withCurrentPillDimensions,
  DEFAULT_LIST_FILTER,
} from "./list-filter";
import type { PillFilter, ListFilterState, TaskListRow, CommitmentListRow, ExpectationListRow } from "./list-filter";
import type { FilterState, StatusMode } from "./filter-tree";
import type { MindmapNode, NodeKind } from "./tree-layout";
import { testKey } from "@/test/scope-key";
import { storedRowId } from "@/test/stored-id";
import { ALL_FILTER, ALL_LIST_FILTER } from "@/test/all-filter";

function n(id: string, kind: NodeKind, extra: Partial<MindmapNode> = {}): MindmapNode {
  return { id, kind, title: id, position: 0, tagIds: [], children: [], ...extra };
}

function row(over: Partial<TaskListRow> = {}): TaskListRow {
  return {
    node: n("task-1", "task", { status: "todo" }),
    ancestors: [],
    goalRef: "goal-1",
    goalStatus: "active",
    projectRef: "project-1",
    projectStatus: "active",
    dependencyRefs: [],
    isBlocked: false,
    isAgentic: false,
    isAsynchronous: false,
    heldByBlockedAncestor: false,
    hasPrivateAncestor: false,
    scopeTokens: ["unscoped", "unplanned"],
    ...over,
  };
}

const lf = (over: Partial<ListFilterState> = {}): ListFilterState => ({
  ...ALL_LIST_FILTER,
  ...over,
  pills: { ...ALL_LIST_FILTER.pills, ...(over.pills ?? {}) },
});

const sf = (over: Partial<FilterState> = {}): FilterState => ({ ...ALL_FILTER, ...over });

describe("matchesPillGroup", () => {
  it("passes with no filters", () => {
    expect(matchesPillGroup([], ["x"])).toBe(true);
  });

  it("any: matches if the row has at least one any-pill value", () => {
    const filters: PillFilter[] = [{ value: "a", mode: "any" }, { value: "b", mode: "any" }];
    expect(matchesPillGroup(filters, ["b"])).toBe(true);
    expect(matchesPillGroup(filters, ["c"])).toBe(false);
  });

  it("all: matches only if the row has every all-pill value", () => {
    const filters: PillFilter[] = [{ value: "a", mode: "all" }, { value: "b", mode: "all" }];
    expect(matchesPillGroup(filters, ["a", "b"])).toBe(true);
    expect(matchesPillGroup(filters, ["a"])).toBe(false);
  });

  it("exclude: fails if the row has any exclude-pill value", () => {
    const filters: PillFilter[] = [{ value: "a", mode: "exclude" }];
    expect(matchesPillGroup(filters, ["a"])).toBe(false);
    expect(matchesPillGroup(filters, ["b"])).toBe(true);
  });

  it("combines any ∧ all ∧ ¬exclude", () => {
    const filters: PillFilter[] = [
      { value: "a", mode: "any" },
      { value: "b", mode: "all" },
      { value: "c", mode: "exclude" },
    ];
    expect(matchesPillGroup(filters, ["a", "b"])).toBe(true);
    expect(matchesPillGroup(filters, ["a", "b", "c"])).toBe(false);
    expect(matchesPillGroup(filters, ["b"])).toBe(false); // fails the any clause
  });
});

describe("deriveScopeStateTokens", () => {
  it("unscoped + unplanned when neither is set", () => {
    expect(deriveScopeStateTokens(n("t", "task"))).toEqual(["unscoped", "unplanned"]);
  });

  it("scope lifecycle token when scoped", () => {
    const node = n("t", "task", { timeScope: { start_id: testKey(1), end_id: testKey(1) }, timing: "lapsed", overdue: true });
    expect(deriveScopeStateTokens(node)).toContain("overdue");
  });

  it("an unscoped task past a due of its own reads overdue", () => {
    const node = n("t", "task", { timing: "active", overdue: true });
    expect(deriveScopeStateTokens(node)).toEqual(["overdue", "unplanned"]);
  });

  it("a completed-but-lapsed task still reads as active here (dimension predates archivedMode)", () => {
    // Preserves this dimension's exact pre-existing behavior: a Done task never got a "lapsed"/
    // "overdue" scope-state token before Resolution existed, even though it's now `archived: true`.
    const node = n("t", "task", {
      status: "done", timeScope: { start_id: testKey(1), end_id: testKey(1) }, timing: "lapsed", resolution: "completed", archived: true,
    });
    expect(deriveScopeStateTokens(node)).toContain("active");
    expect(deriveScopeStateTokens(node)).not.toContain("lapsed");
  });

  it("planned when a Plan is set, independent of scope state", () => {
    const node = n("t", "task", { plan: { start_id: testKey(1), end_id: testKey(1) } });
    expect(deriveScopeStateTokens(node)).toEqual(["unscoped", "planned"]);
  });
});

describe("filterTaskList", () => {
  it("all preset shows everything", () => {
    const rows = [row({ node: n("task-done", "task", { status: "done" }) })];
    expect(filterTaskList(rows, sf({ statusMode: "all" }), lf()).map((r) => r.node.id)).toEqual(["task-done"]);
  });

  it("plan preset hides done tasks", () => {
    const rows = [row({ node: n("task-done", "task", { status: "done" }) })];
    expect(filterTaskList(rows, sf({ statusMode: "plan" }), lf())).toHaveLength(0);
  });

  it("start preset drops a task with a blocked ancestor even though the task itself isn't blocked", () => {
    const rows = [row({ heldByBlockedAncestor: true })];
    expect(filterTaskList(rows, sf({ statusMode: "start" }), lf())).toHaveLength(0);
  });

  it("shows a not-yet-open occurrence under All and hides it under Plan/Start/Do", () => {
    // Same rule the canvas applies, on the flat list: All is the preset that shows everything,
    // including this evening's habit item at breakfast.
    const evening = n("evening", "task", {
      status: "todo",
      timing: "pending",
      ...occurrenceRow({ habitId: 3, itemType: "flow_task", itemId: 4, cycleId: 12 }),
    });
    const rows = [row({ node: evening })];
    expect(filterTaskList(rows, sf({ statusMode: "all" }), lf())).toHaveLength(1);
    for (const statusMode of ["plan", "start", "do"] as const) {
      expect(filterTaskList(rows, sf({ statusMode }), lf()), statusMode).toHaveLength(0);
    }
  });

  it("hides a row whose habit-occurrence ancestor has not opened yet", () => {
    // The canvas prunes the subtree; a flat list has to walk for it.
    const ancestor = n("evening", "task", {
      timing: "pending",
      ...occurrenceRow({ habitId: 3, itemType: "flow_task", itemId: 4, cycleId: 12 }),
    });
    const rows = [row({ ancestors: [ancestor] })];
    expect(filterTaskList(rows, sf({ statusMode: "all" }), lf())).toHaveLength(1);
    expect(filterTaskList(rows, sf({ statusMode: "plan" }), lf())).toHaveLength(0);
  });

  it("do preset keeps only in-progress tasks", () => {
    const rows = [
      row({ node: n("task-ip", "task", { status: "in_progress" }) }),
      row({ node: n("task-todo", "task", { status: "todo" }) }),
    ];
    expect(filterTaskList(rows, sf({ statusMode: "do" }), lf()).map((r) => r.node.id)).toEqual(["task-ip"]);
  });

  it("unblock preset shows only blocked tasks and ignores the shared status mode", () => {
    const rows = [
      row({ node: n("task-blocked", "task", { status: "done" }), isBlocked: true }),
      row({ node: n("task-open", "task", { status: "todo" }), isBlocked: false }),
    ];
    expect(filterTaskList(rows, sf({ statusMode: "plan" }), lf({ preset: "unblock" })).map((r) => r.node.id))
      .toEqual(["task-blocked"]);
  });

  it("unblock preset shows blocked tasks while Start is the shared preset", () => {
    const rows = [
      row({ node: n("task-blocked", "task", { status: "todo", blockReasons: ["waiting"] }), isBlocked: true }),
      row({ node: n("task-open", "task", { status: "todo" }), isBlocked: false }),
    ];
    expect(filterTaskList(rows, sf({ statusMode: "start" }), lf({ preset: "unblock" })).map((r) => r.node.id))
      .toEqual(["task-blocked"]);
  });

  it("unblock preset shows a backlogged blocked task the shared Start preset would have set aside", () => {
    const rows = [row({
      node: n("task-blocked", "task", { status: "todo", backlogged: true, blockReasons: ["waiting"] }),
      isBlocked: true,
    })];
    expect(filterTaskList(rows, sf({ statusMode: "start" }), lf({ preset: "unblock" })).map((r) => r.node.id))
      .toEqual(["task-blocked"]);
  });

  it("unblock preset still hard-hides a private blocked task while Private Mode is off", () => {
    const rows = [row({
      node: n("task-blocked", "task", { status: "todo", isPrivate: true, blockReasons: ["waiting"] }),
      isBlocked: true,
    })];
    expect(filterTaskList(rows, sf({ statusMode: "start", privateMode: false }), lf({ preset: "unblock" }))).toEqual([]);
  });

  describe("the Review option", () => {
    const review = { kind: "agentic", status: "review" } as const;
    const onAgent = { kind: "agentic", status: "on_agent" } as const;
    const reviewRow = (id: string, extra: Partial<MindmapNode> = {}, over: Partial<TaskListRow> = {}) =>
      row({ node: n(id, "task", { status: "review", taskStatus: review, ...extra }), isAgentic: true, ...over });
    const ids = (rows: TaskListRow[], shared = sf({ statusMode: "start" })) =>
      filterTaskList(rows, shared, lf({ preset: "review" })).map((r) => r.node.id);

    it("keeps the Review tasks Start would hide, and nothing that does not read Review", () => {
      const rows = [
        reviewRow("task-blocked", {}, { isBlocked: true }),
        reviewRow("task-aside", { backlogged: true }),
        reviewRow("task-plain"),
        row({ node: n("task-onagent", "task", { status: "on_agent", taskStatus: onAgent }), isAgentic: true }),
        row({ node: n("task-todo", "task", { status: "todo" }) }),
      ];
      expect(ids(rows)).toEqual(["task-blocked", "task-aside", "task-plain"]);
    });

    it("lists a sub-item only when it reads Review itself", () => {
      const parent = n("task-parent", "task", { status: "review", taskStatus: review });
      const rows = [
        reviewRow("task-parent"),
        row({ node: n("task-child", "task", { status: "todo" }), ancestors: [parent] }),
        reviewRow("task-nested", {}, { ancestors: [n("task-plain-parent", "task", { status: "todo" })] }),
      ];
      expect(ids(rows)).toEqual(["task-parent", "task-nested"]);
    });

    it("hides an archived Review task unless the Archived pill includes it", () => {
      const rows = [reviewRow("task-archived", { archived: true })];
      expect(ids(rows)).toEqual([]);
      expect(ids(rows, sf({ archivedMode: "include" }))).toEqual(["task-archived"]);
    });

    it("leaves the Commitments and Expectations out", () => {
      const commitments = [{
        node: n("commitment-1", "commitment", { verdict: "unresolved" }), ancestors: [], hasPrivateAncestor: false,
        scopeTokens: ["unscoped", "unplanned"],
      }] satisfies CommitmentListRow[];
      expect(filterCommitmentList(commitments, sf(), lf({ preset: "review" }))).toEqual([]);
    });
  });

  describe("the On Agent option", () => {
    const held = (id: string, extra: Partial<MindmapNode> = {}, over: Partial<TaskListRow> = {}) =>
      row({ node: n(id, "task", { status: "on_agent", taskStatus: { kind: "agentic", status: "on_agent" }, ...extra }), isAgentic: true, ...over });
    const ids = (rows: TaskListRow[], shared = sf({ statusMode: "start" })) =>
      filterTaskList(rows, shared, lf({ preset: "on_agent" })).map((r) => r.node.id);

    it("keeps every On Agent task, blocked and backlogged ones included, and nothing else", () => {
      const rows = [
        held("task-blocked", {}, { isBlocked: true }),
        held("task-aside", { backlogged: true }),
        held("task-plain"),
        row({ node: n("task-review", "task", { status: "review", taskStatus: { kind: "agentic", status: "review" } }), isAgentic: true }),
        row({ node: n("task-todo", "task", { status: "todo" }) }),
      ];
      expect(ids(rows)).toEqual(["task-blocked", "task-aside", "task-plain"]);
    });

    it("hides an archived one unless the Archived pill includes it", () => {
      const rows = [held("task-archived", { archived: true })];
      expect(ids(rows)).toEqual([]);
      expect(ids(rows, sf({ archivedMode: "include" }))).toEqual(["task-archived"]);
    });

    it("leaves the Commitments and Expectations out", () => {
      const commitments = [{
        node: n("commitment-1", "commitment", { verdict: "unresolved" }), ancestors: [], hasPrivateAncestor: false,
        scopeTokens: ["unscoped", "unplanned"],
      }] satisfies CommitmentListRow[];
      expect(filterCommitmentList(commitments, sf(), lf({ preset: "on_agent" }))).toEqual([]);
      const waits = [{
        node: n("wait-1", "expectation", { status: "pending" }), ancestors: [], hasPrivateAncestor: false,
        scopeTokens: ["unscoped", "unplanned"],
      }] satisfies ExpectationListRow[];
      expect(filterExpectationList(waits, sf(), lf({ preset: "on_agent" }))).toEqual([]);
    });
  });

  it("hard-hides a private task while Private Mode is off", () => {
    const rows = [row({ node: n("task-private", "task", { status: "todo", isPrivate: true }) })];
    expect(filterTaskList(rows, sf({ privateMode: false }), lf())).toHaveLength(0);
  });

  it("hard-hides a task nested under a private ancestor, even though the task itself isn't marked", () => {
    const rows = [row({ node: n("task-child", "task", { status: "todo", isPrivate: false }), hasPrivateAncestor: true })];
    expect(filterTaskList(rows, sf({ privateMode: false }), lf())).toHaveLength(0);
  });

  it("does not hide a non-private task with no private ancestor", () => {
    const rows = [row({ node: n("task-clean", "task", { status: "todo", isPrivate: false }), hasPrivateAncestor: false })];
    expect(filterTaskList(rows, sf({ privateMode: false }), lf())).toHaveLength(1);
  });

  it("shows a private task and one under a private ancestor once Private Mode is on", () => {
    const rows = [
      row({ node: n("task-private", "task", { status: "todo", isPrivate: true }) }),
      row({ node: n("task-child", "task", { status: "todo", isPrivate: false }), hasPrivateAncestor: true }),
    ];
    expect(filterTaskList(rows, sf({ privateMode: true }), lf())).toHaveLength(2);
  });

  it("dependency filter (exclude) drops a task depending on the excluded target", () => {
    const rows = [row({ dependencyRefs: ["task-9"] })];
    const filter = lf({ pills: { ...ALL_LIST_FILTER.pills, dependency: [{ value: "task-9", mode: "exclude" }] } });
    expect(filterTaskList(rows, sf(), filter)).toHaveLength(0);
  });

  it("goal status filter matches the resolved goal's status, not the task's own", () => {
    const rows = [row({ goalStatus: "achieved" })];
    const passFilter = lf({ pills: { ...ALL_LIST_FILTER.pills, goalStatus: [{ value: "achieved", mode: "any" }] } });
    const failFilter = lf({ pills: { ...ALL_LIST_FILTER.pills, goalStatus: [{ value: "frozen", mode: "any" }] } });
    expect(filterTaskList(rows, sf(), passFilter)).toHaveLength(1);
    expect(filterTaskList(rows, sf(), failFilter)).toHaveLength(0);
  });

  it("a task with no resolved goal never matches a goal status filter", () => {
    const rows = [row({ goalRef: null, goalStatus: null })];
    const filter = lf({ pills: { ...ALL_LIST_FILTER.pills, goalStatus: [{ value: "active", mode: "any" }] } });
    expect(filterTaskList(rows, sf(), filter)).toHaveLength(0);
  });

  it("scope-state filter: unscoped and planned combine on the same row", () => {
    const rows = [row({ scopeTokens: ["unscoped", "planned"] })];
    const filter = lf({
      pills: {
        ...ALL_LIST_FILTER.pills,
        scopeState: [{ value: "unscoped", mode: "all" }, { value: "planned", mode: "all" }],
      },
    });
    expect(filterTaskList(rows, sf(), filter)).toHaveLength(1);
  });

  it("blocked filter (any=blocked) keeps only blocked tasks", () => {
    const rows = [row({ isBlocked: true }), row({ node: n("task-2", "task"), isBlocked: false })];
    const filter = lf({ pills: { ...ALL_LIST_FILTER.pills, blocked: [{ value: "blocked", mode: "any" }] } });
    expect(filterTaskList(rows, sf(), filter).map((r) => r.isBlocked)).toEqual([true]);
  });

  it("combines the shared tag filter with a list-exclusive filter", () => {
    const rows = [row({ node: n("task-1", "task", { status: "todo", tagIds: [storedRowId(5)] }) })];
    const shared = sf({ tagFilters: [{ tagId: storedRowId(5), mode: "any" }] });
    const filter = lf({ pills: { ...ALL_LIST_FILTER.pills, taskStatus: [{ value: "todo", mode: "all" }] } });
    expect(filterTaskList(rows, shared, filter)).toHaveLength(1);
    expect(filterTaskList(rows, sf({ tagFilters: [{ tagId: storedRowId(6), mode: "any" }] }), filter)).toHaveLength(0);
  });
});

describe("filterTaskList — archived tasks under the Plan preset", () => {
  const archivedTask = () =>
    n("task-archived", "task", {
      status: "todo", timeScope: { start_id: testKey(1), end_id: testKey(1) }, timing: "lapsed",
      resolution: "missed", archived: true,
    });

  it("plan preset hides a task whose effective Archival is archived, even when it isn't done", () => {
    expect(filterTaskList([row({ node: archivedTask() })], sf({ statusMode: "plan" }), lf())).toEqual([]);
  });

  it("archivedMode include force-shows an archived task under Plan", () => {
    const kept = filterTaskList([row({ node: archivedTask() })], sf({ statusMode: "plan", archivedMode: "include" }), lf());
    expect(kept.map((r) => r.node.id)).toEqual(["task-archived"]);
  });

  it("archivedMode include force-shows a lapsed task under Start", () => {
    const kept = filterTaskList([row({ node: archivedTask() })], sf({ statusMode: "start", archivedMode: "include" }), lf());
    expect(kept.map((r) => r.node.id)).toEqual(["task-archived"]);
  });

  it("plan preset still shows an unfinished task that is merely overdue, not archived", () => {
    const overdue = n("task-overdue", "task", {
      status: "todo", timeScope: { start_id: testKey(1), end_id: testKey(1) }, timing: "lapsed", overdue: true,
    });
    const kept = filterTaskList([row({ node: overdue })], sf({ statusMode: "plan" }), lf());
    expect(kept.map((r) => r.node.id)).toEqual(["task-overdue"]);
  });
});

describe("filterTaskList — tasks inside a Frozen/Archived Project", () => {
  // A row under an archived Project arrives from the backend reading archived.
  const under = (status: string, projectId = "project-1") =>
    row({
      node: n("task-1", "task", { status: "todo", archived: status === "archived" }),
      ancestors: [n(projectId, "project", { status }), n("domain-1", "domain")],
    });

  it("plan preset hides a task inside a frozen project", () => {
    expect(filterTaskList([under("frozen")], sf({ statusMode: "plan" }), lf())).toEqual([]);
  });

  it("start preset hides a task inside an archived project", () => {
    expect(filterTaskList([under("archived")], sf({ statusMode: "start" }), lf())).toEqual([]);
  });

  it("plan preset still shows a task inside an achieved project", () => {
    expect(filterTaskList([under("achieved")], sf({ statusMode: "plan" }), lf())).toHaveLength(1);
  });

  it("all preset still shows a task inside a frozen project", () => {
    expect(filterTaskList([under("frozen")], sf({ statusMode: "all" }), lf())).toHaveLength(1);
  });

  it("hides a task whose outer project is frozen even when the nearest one is active", () => {
    const nested = row({
      ancestors: [n("project-outer", "project", { status: "frozen" }), n("project-inner", "project", { status: "active" })],
      projectStatus: "active",
    });
    expect(filterTaskList([nested], sf({ statusMode: "plan" }), lf())).toEqual([]);
  });
});

/**
 * The Antecedent dimension: a pill matches a row when the picked node stands anywhere on its
 * ancestor chain, at any depth and of any kind.
 *
 * This is not what entering a subtree does, which is why both exist. Subtree entry re-roots and
 * drops everything outside the branch; a pill keeps the whole board on screen and narrows it, and
 * carries Exclude, which subtree entry has no equivalent of at all.
 */
describe("filterTaskList — Antecedent", () => {
  const aspect = n("aspect-1", "aspect");
  const project = n("project-1", "project", { status: "active" });
  const goal = n("goal-1", "goal", { status: "active" });
  const elsewhere = n("aspect-2", "aspect");

  // Two rows inside ARLESH at different depths, one outside it entirely.
  const deep = row({ node: n("task-deep", "task", { status: "todo" }), ancestors: [aspect, project, goal] });
  const shallow = row({ node: n("task-shallow", "task", { status: "todo" }), ancestors: [aspect, project] });
  const outside = row({ node: n("task-outside", "task", { status: "todo" }), ancestors: [elsewhere] });
  const rows = [deep, shallow, outside];

  const kept = (pills: PillFilter[]): string[] =>
    filterTaskList(rows, sf(), lf({ pills: { ...ALL_LIST_FILTER.pills, antecedent: pills } }))
      .map((r) => r.node.id);

  it("Any keeps every descendant of the picked node, at any depth", () => {
    expect(kept([{ value: "project-1", mode: "any" }])).toEqual(["task-deep", "task-shallow"]);
  });

  it("matches a node at the far end of the chain, not just the immediate parent", () => {
    // The Parent dimension could only ever have answered "goal-1" for the deep row.
    expect(kept([{ value: "aspect-1", mode: "any" }])).toEqual(["task-deep", "task-shallow"]);
  });

  it("All requires every picked node on the same chain", () => {
    expect(kept([
      { value: "project-1", mode: "all" },
      { value: "goal-1", mode: "all" },
    ])).toEqual(["task-deep"]);
  });

  it("Exclude hides that whole branch and nothing else — the question subtree entry cannot ask", () => {
    expect(kept([{ value: "project-1", mode: "exclude" }])).toEqual(["task-outside"]);
  });

  it("a row with no ancestors at all matches no antecedent pill", () => {
    const rootLevel = row({ node: n("task-root", "task", { status: "todo" }), ancestors: [] });
    const filter = lf({
      pills: { ...ALL_LIST_FILTER.pills, antecedent: [{ value: "aspect-1", mode: "any" }] },
    });
    expect(filterTaskList([rootLevel], sf(), filter)).toEqual([]);
  });

  // Both filter entry points run the same extracted predicate, and this pins that they cannot drift.
  it("is applied on the focus-exempt path too, which only spares the focused row", () => {
    const filter = lf({
      pills: { ...ALL_LIST_FILTER.pills, antecedent: [{ value: "project-1", mode: "any" }] },
    });
    const { rows: keptRows, exemptedIds } = filterTaskListWithFocus(rows, sf(), filter, "task-outside");
    expect(keptRows.map((r) => r.node.id)).toEqual(["task-deep", "task-shallow", "task-outside"]);
    expect([...exemptedIds]).toEqual(["task-outside"]);
  });
});

describe("withCurrentPillDimensions", () => {
  it("drops a retired dimension, so a filter saved before it was removed stops narrowing the list", () => {
    // A blob written while Parent was still a dimension, before the path header made it a
    // restatement. The key is simply no longer read, so it cannot come back as an invisible filter.
    const restored = withCurrentPillDimensions({
      preset: "all",
      pills: { ...ALL_LIST_FILTER.pills, parent: [{ value: "goal-1", mode: "any" }] },
    });
    expect(restored.pills).toEqual(DEFAULT_LIST_FILTER.pills);
    expect(filterTaskList([row()], sf(), restored)).toHaveLength(1);
  });

  it("fills in a dimension the saved filter never had, so nothing reads an undefined pill list", () => {
    const restored = withCurrentPillDimensions({ preset: "do", pills: { antecedent: [{ value: "goal-1", mode: "any" }] } });
    expect(restored.preset).toBe("do");
    expect(restored.pills.antecedent).toEqual([{ value: "goal-1", mode: "any" }]);
    expect(restored.pills.blocked).toEqual([]);
  });

  it("survives a filter persisted before Agentic was a dimension", () => {
    // The shape a user's stored filter has today: every dimension but the new one. It must come
    // back as an empty pill list rather than undefined, and must narrow nothing.
    const beforeAgentic: Record<string, unknown> = { ...ALL_LIST_FILTER.pills };
    delete beforeAgentic.agentic;
    const restored = withCurrentPillDimensions({ preset: "all", pills: beforeAgentic });
    expect(restored.pills.agentic).toEqual([]);
    expect(filterTaskList([row({ isAgentic: true }), row({ isAgentic: false })], sf(), restored))
      .toHaveLength(2);
  });

  it("drops a saved pill that is not a pill at all", () => {
    const restored = withCurrentPillDimensions({
      preset: "all",
      pills: { antecedent: ["goal-1", { value: "goal-2", mode: "nope" }, { value: "goal-3", mode: "all" }] },
    });
    expect(restored.pills.antecedent).toEqual([{ value: "goal-3", mode: "all" }]);
  });
});

describe("filterTaskList — Agentic", () => {
  const agentic = row({ node: n("task-a", "task", { status: "todo" }), isAgentic: true });
  const manual = row({ node: n("task-m", "task", { status: "todo" }), isAgentic: false });

  it("shows both when no Agentic pill is set", () => {
    expect(filterTaskList([agentic, manual], sf(), lf())).toHaveLength(2);
  });

  it("keeps only agentic rows under an Any pill", () => {
    const filtered = filterTaskList([agentic, manual], sf(), lf({ pills: { ...ALL_LIST_FILTER.pills, agentic: [{ value: "agentic", mode: "any" }] } }));
    expect(filtered.map((r) => r.node.id)).toEqual(["task-a"]);
  });

  it("keeps only the rest under a Not-agentic pill", () => {
    const filtered = filterTaskList([agentic, manual], sf(), lf({ pills: { ...ALL_LIST_FILTER.pills, agentic: [{ value: "agentic", mode: "exclude" }] } }));
    expect(filtered.map((r) => r.node.id)).toEqual(["task-m"]);
  });

  it("drops agentic rows under an Exclusion pill", () => {
    const filtered = filterTaskList([agentic, manual], sf(), lf({ pills: { ...ALL_LIST_FILTER.pills, agentic: [{ value: "agentic", mode: "exclude" }] } }));
    expect(filtered.map((r) => r.node.id)).toEqual(["task-m"]);
  });

  it("intersects an All pill with another dimension rather than replacing it", () => {
    const blocked = row({ node: n("task-b", "task", { status: "todo" }), isAgentic: true, isBlocked: true });
    const filtered = filterTaskList([agentic, manual, blocked], sf(), lf({
      pills: {
        ...ALL_LIST_FILTER.pills,
        agentic: [{ value: "agentic", mode: "all" }],
        blocked: [{ value: "blocked", mode: "all" }],
      },
    }));
    expect(filtered.map((r) => r.node.id)).toEqual(["task-b"]);
  });

  it("leaves the delegated/undelegated question alone — a row can be agentic and anything else", () => {
    // The two are independent by design: the flag says the work suits an agent, a delegate says
    // who holds it. Nothing in this dimension may touch another.
    const filtered = filterTaskList([agentic, manual], sf(), lf({ pills: { ...ALL_LIST_FILTER.pills, agentic: [{ value: "agentic", mode: "any" }] } }));
    expect(filtered).toHaveLength(1);
  });
});

describe("filterTaskList — yes/no flags as one group", () => {
  const both = row({ node: n("task-b", "task", { status: "todo" }), isAgentic: true, isAsynchronous: true });
  const agent = row({ node: n("task-a", "task", { status: "todo" }), isAgentic: true });
  const wait = row({ node: n("task-w", "task", { status: "todo" }), isAsynchronous: true });
  const plain = row({ node: n("task-p", "task", { status: "todo" }) });
  const rows = [both, agent, wait, plain];
  const ids = (filtered: TaskListRow[]) => filtered.map((r) => r.node.id);

  it("Agentic (Any) with Asynchronous (Any) keeps what is either", () => {
    const pills = { ...ALL_LIST_FILTER.pills, agentic: [{ value: "agentic", mode: "any" as const }], asynchronous: [{ value: "asynchronous", mode: "any" as const }] };
    expect(ids(filterTaskList(rows, sf(), lf({ pills })))).toEqual(["task-b", "task-a", "task-w"]);
  });

  it("Agentic (All) with Asynchronous (All) keeps only what is both", () => {
    const pills = { ...ALL_LIST_FILTER.pills, agentic: [{ value: "agentic", mode: "all" as const }], asynchronous: [{ value: "asynchronous", mode: "all" as const }] };
    expect(ids(filterTaskList(rows, sf(), lf({ pills })))).toEqual(["task-b"]);
  });

  it("an Any flag with a Not flag: agentic or asynchronous, but not blocked", () => {
    const blockedAgent = row({ node: n("task-x", "task", { status: "todo" }), isAgentic: true, isBlocked: true });
    const pills = {
      ...ALL_LIST_FILTER.pills,
      agentic: [{ value: "agentic", mode: "any" as const }],
      asynchronous: [{ value: "asynchronous", mode: "any" as const }],
      blocked: [{ value: "blocked", mode: "exclude" as const }],
    };
    expect(ids(filterTaskList([...rows, blockedAgent], sf(), lf({ pills })))).toEqual(["task-b", "task-a", "task-w"]);
  });
});

describe("filterTaskList — Private", () => {
  const own = row({ node: n("task-p", "task", { status: "todo", isPrivate: true }) });
  const inherited = row({ node: n("task-i", "task", { status: "todo" }), hasPrivateAncestor: true });
  const open = row({ node: n("task-o", "task", { status: "todo" }) });
  const on = sf({ privateMode: true });

  it("keeps the private rows — marked, or under something marked — under a Private pill", () => {
    const filtered = filterTaskList([own, inherited, open], on, lf({ pills: { ...ALL_LIST_FILTER.pills, private: [{ value: "private", mode: "all" }] } }));
    expect(filtered.map((r) => r.node.id)).toEqual(["task-p", "task-i"]);
  });

  it("keeps the rest under a Not private pill", () => {
    const filtered = filterTaskList([own, inherited, open], on, lf({ pills: { ...ALL_LIST_FILTER.pills, private: [{ value: "private", mode: "exclude" }] } }));
    expect(filtered.map((r) => r.node.id)).toEqual(["task-o"]);
  });
});

describe("filterTaskList — Asynchronous", () => {
  const waiting = row({ node: n("task-w", "task", { status: "todo" }), isAsynchronous: true });
  const doing = row({ node: n("task-d", "task", { status: "todo" }), isAsynchronous: false });

  it("shows both when no Asynchronous pill is set", () => {
    expect(filterTaskList([waiting, doing], sf(), lf())).toHaveLength(2);
  });

  it("keeps only asynchronous rows under an Any pill", () => {
    const filtered = filterTaskList([waiting, doing], sf(), lf({ pills: { ...ALL_LIST_FILTER.pills, asynchronous: [{ value: "asynchronous", mode: "any" }] } }));
    expect(filtered.map((r) => r.node.id)).toEqual(["task-w"]);
  });

  it("keeps only the rest under a Not-asynchronous pill", () => {
    const filtered = filterTaskList([waiting, doing], sf(), lf({ pills: { ...ALL_LIST_FILTER.pills, asynchronous: [{ value: "asynchronous", mode: "exclude" }] } }));
    expect(filtered.map((r) => r.node.id)).toEqual(["task-d"]);
  });

  it("drops asynchronous rows under an Exclusion pill", () => {
    const filtered = filterTaskList([waiting, doing], sf(), lf({ pills: { ...ALL_LIST_FILTER.pills, asynchronous: [{ value: "asynchronous", mode: "exclude" }] } }));
    expect(filtered.map((r) => r.node.id)).toEqual(["task-d"]);
  });

  it("intersects an All pill with another dimension rather than replacing it", () => {
    const both = row({ node: n("task-b", "task", { status: "todo" }), isAsynchronous: true, isAgentic: true });
    const filtered = filterTaskList([waiting, doing, both], sf(), lf({
      pills: {
        ...ALL_LIST_FILTER.pills,
        asynchronous: [{ value: "asynchronous", mode: "all" }],
        agentic: [{ value: "agentic", mode: "all" }],
      },
    }));
    expect(filtered.map((r) => r.node.id)).toEqual(["task-b"]);
  });

  it("survives a filter persisted before Asynchronous was a dimension", () => {
    const before: Record<string, unknown> = { ...ALL_LIST_FILTER.pills };
    delete before.asynchronous;
    const restored = withCurrentPillDimensions({ preset: "all", pills: before });
    expect(restored.pills.asynchronous).toEqual([]);
    expect(filterTaskList([waiting, doing], sf(), restored)).toHaveLength(2);
  });
});

describe("filterTaskList — Backlog", () => {
  const aside = row({ node: n("task-aside", "task", { status: "todo", backlogged: true }) });
  const live = row({ node: n("task-live", "task", { status: "todo" }) });
  // A live sub-step under a set-aside parent: hidden with it, exactly as on the canvas.
  const substep = row({
    node: n("task-substep", "task", { status: "todo" }),
    ancestors: [n("task-aside", "task", { status: "todo", backlogged: true })],
  });
  const rows = [aside, live, substep];
  const kept = (shared: Partial<FilterState>, list: Partial<ListFilterState> = {}) =>
    filterTaskList(rows, sf(shared), lf(list)).map((r) => r.node.id);

  it("Plan hides a backlogged row and everything under it", () => {
    expect(kept({ statusMode: "plan" })).toEqual(["task-live"]);
  });

  it("Start hides a backlogged row and everything under it", () => {
    expect(kept({ statusMode: "start" })).toEqual(["task-live"]);
  });

  it("All lists a backlogged row", () => {
    expect(kept({ statusMode: "all" })).toContain("task-aside");
  });

  it("the Backlog preset lists only what was set aside, plus what sits under it", () => {
    expect(kept({ statusMode: "backlog" })).toEqual(["task-aside", "task-substep"]);
  });

  it("the Backlog pill's Include brings the rows back under Plan", () => {
    expect(kept({ statusMode: "plan", backlogMode: "include" })).toEqual([
      "task-aside", "task-live", "task-substep",
    ]);
  });

  it("the Backlog pill's Exclude drops them even under All", () => {
    expect(kept({ statusMode: "all", backlogMode: "exclude" })).toEqual(["task-live"]);
  });
});

describe("filterTaskList — a window that has not begun, under Start", () => {
  const ahead = row({ node: n("task-ahead", "task", { status: "todo", timing: "pending" }) });
  const now = row({ node: n("task-now", "task", { status: "todo", timing: "active" }) });
  // A sub-step with its own open window under a parent whose window is still ahead.
  const ownWindow = row({
    node: n("task-own-now", "task", { status: "todo", timing: "active" }),
    ancestors: [n("task-ahead", "task", { status: "todo", timing: "pending" })],
  });
  // The check already due on a wait whose own window has not begun.
  const check = row({
    node: n("task-check", "task", { status: "todo", timing: "active" }),
    ancestors: [n("expectation-ahead", "expectation", { status: "pending", timing: "pending" })],
  });
  const rows = [ahead, now, ownWindow, check];
  const kept = (shared: Partial<FilterState>) => filterTaskList(rows, sf(shared), lf()).map((r) => r.node.id);

  it("Start drops the row still ahead and the check under the wait still ahead", () => {
    expect(kept({ statusMode: "start" })).toEqual(["task-now", "task-own-now"]);
  });

  it("Plan keeps them all: only Start asks what is in scope now", () => {
    expect(kept({ statusMode: "plan" })).toEqual(["task-ahead", "task-now", "task-own-now", "task-check"]);
  });
});

describe("filterCommitmentList", () => {
  function commitmentRow(over: Partial<CommitmentListRow> = {}): CommitmentListRow {
    return {
      node: n("commitment-1", "commitment", { verdict: "unresolved", timing: "active" }),
      ancestors: [n("project-1", "project", { status: "active" })],
      hasPrivateAncestor: false,
      scopeTokens: ["active", "unplanned"],
      ...over,
    };
  }

  const kept = (rows: CommitmentListRow[], shared = sf(), list = lf()): string[] =>
    filterCommitmentList(rows, shared, list).map((r) => r.node.id);

  it("reads the same preset rules the Mindmap does", () => {
    const unresolved = commitmentRow();
    const settled = commitmentRow({
      node: n("commitment-2", "commitment", { verdict: "kept", timing: "active" }),
    });
    const brokenOpen = commitmentRow({
      node: n("commitment-3", "commitment", { verdict: "broken", timing: "active" }),
    });
    const brokenShut = commitmentRow({
      node: n("commitment-4", "commitment", { verdict: "broken", timing: "lapsed" }),
    });
    const rows = [unresolved, settled, brokenOpen, brokenShut];

    expect(kept(rows, sf({ statusMode: "all" }))).toEqual([
      "commitment-1", "commitment-2", "commitment-3", "commitment-4",
    ]);
    expect(kept(rows, sf({ statusMode: "plan" }))).toEqual(["commitment-1"]);
    expect(kept(rows, sf({ statusMode: "start" }))).toEqual(["commitment-1"]);
    expect(kept(rows, sf({ statusMode: "do" }))).toEqual(["commitment-1"]);
  });

  it("is empty under Unblock and Backlog, which are about states a commitment cannot be in", () => {
    const rows = [commitmentRow()];
    expect(kept(rows, sf(), lf({ preset: "unblock" }))).toEqual([]);
    expect(kept(rows, sf(), lf({ preset: "backlog" }))).toEqual([]);
  });

  it("filters by verdict", () => {
    const rows = [
      commitmentRow(),
      commitmentRow({ node: n("commitment-2", "commitment", { verdict: "broken", timing: "active" }) }),
      commitmentRow({ node: n("commitment-3", "commitment", { verdict: "kept", timing: "active" }) }),
    ];
    const brokenOnly = lf({ pills: { ...ALL_LIST_FILTER.pills, verdict: [{ value: "broken", mode: "any" }] } });
    expect(kept(rows, sf({ statusMode: "all" }), brokenOnly)).toEqual(["commitment-2"]);
  });

  it("ignores the pill dimensions a commitment does not have", () => {
    // Asking to see in-progress tasks is not a reason to empty the commitments band: the
    // dimension does not apply, so it is not a test the row can fail.
    const withTaskPill = lf({
      pills: {
        ...ALL_LIST_FILTER.pills,
        taskStatus: [{ value: "in_progress", mode: "any" }],
        blocked: [{ value: "blocked", mode: "any" }],
        dependency: [{ value: "task-9", mode: "any" }],
      },
    });
    expect(kept([commitmentRow()], sf(), withTaskPill)).toEqual(["commitment-1"]);
  });

  // A Commitment hangs off the same tree as everything else, so it has a full ancestor chain and
  // takes the dimension: narrowing to a branch would be a lie if the band above the rows kept
  // showing commitments from outside it.
  it("applies the antecedent pill, at any depth", () => {
    const rows = [commitmentRow({
      ancestors: [n("aspect-1", "aspect"), n("project-1", "project", { status: "active" })],
    })];
    const nearest = lf({ pills: { ...ALL_LIST_FILTER.pills, antecedent: [{ value: "project-1", mode: "any" }] } });
    const distant = lf({ pills: { ...ALL_LIST_FILTER.pills, antecedent: [{ value: "aspect-1", mode: "any" }] } });
    const other = lf({ pills: { ...ALL_LIST_FILTER.pills, antecedent: [{ value: "project-2", mode: "any" }] } });
    expect(kept(rows, sf(), nearest)).toEqual(["commitment-1"]);
    expect(kept(rows, sf(), distant)).toEqual(["commitment-1"]);
    expect(kept(rows, sf(), other)).toEqual([]);
  });

  it("hides a commitment under a private ancestor outside Private Mode", () => {
    const rows = [commitmentRow({ hasPrivateAncestor: true })];
    expect(kept(rows)).toEqual([]);
    expect(kept(rows, sf({ privateMode: true }))).toEqual(["commitment-1"]);
  });

  it("hides a commitment under a shelved project in Plan", () => {
    const rows = [
      commitmentRow({ ancestors: [n("project-1", "project", { status: "frozen" })] }),
    ];
    expect(kept(rows, sf({ statusMode: "plan" }))).toEqual([]);
    expect(kept(rows, sf({ statusMode: "all" }))).toEqual(["commitment-1"]);
  });

  it("hides a commitment under a habit occurrence whose window has not opened", () => {
    // habits.md hides an unopened occurrence together with its own subtree, and the band answers
    // that rule like every other surface: the commitment never outlives the occurrence it hangs on.
    const rows = [
      commitmentRow({
        ancestors: [n("goal-occurrence", "goal", { status: "active", timing: "pending", ...occurrenceRow({ itemType: "flow_goal" }) })],
      }),
    ];
    // All is the one preset that shows the occurrence, so it is the one that keeps the commitment.
    expect(kept(rows, sf({ statusMode: "all" }))).toEqual(["commitment-1"]);
    expect(kept(rows, sf({ statusMode: "plan" }))).toEqual([]);
    expect(kept(rows, sf({ statusMode: "do" }))).toEqual([]);
  });
});

describe("filterTaskListWithFocus — the focus exemption", () => {
  const done = row({ node: n("task-done", "task", { status: "done" }) });
  const todo = row({ node: n("task-todo", "task", { status: "todo" }) });

  it("keeps the row you just completed under Plan, for as long as it is focused", () => {
    const { rows, exemptedIds } = filterTaskListWithFocus([done, todo], sf({ statusMode: "plan" }), lf(), "task-done");
    expect(rows.map((r) => r.node.id)).toEqual(["task-done", "task-todo"]);
    expect(exemptedIds.has("task-done")).toBe(true);
  });

  it("lets it go once focus moves to another row", () => {
    const { rows } = filterTaskListWithFocus([done, todo], sf({ statusMode: "plan" }), lf(), "task-todo");
    expect(rows.map((r) => r.node.id)).toEqual(["task-todo"]);
  });

  it("lets it go when nothing is focused", () => {
    const { rows } = filterTaskListWithFocus([done, todo], sf({ statusMode: "plan" }), lf(), null);
    expect(rows.map((r) => r.node.id)).toEqual(["task-todo"]);
  });

  it("does not leak into the filter's own answer — filterTaskList still drops it", () => {
    expect(filterTaskList([done, todo], sf({ statusMode: "plan" }), lf()).map((r) => r.node.id)).toEqual(["task-todo"]);
  });

  it("overrides a List-View pill filter too, not just the status preset", () => {
    const listFilter = lf({ pills: { ...ALL_LIST_FILTER.pills, taskStatus: [{ value: "todo", mode: "any" }] } });
    const { rows, exemptedIds } = filterTaskListWithFocus([done, todo], sf(), listFilter, "task-done");
    expect(rows.map((r) => r.node.id)).toEqual(["task-done", "task-todo"]);
    expect(exemptedIds.has("task-done")).toBe(true);
  });

  it("marks nothing exempt when the focused row matches on its own merits", () => {
    const { exemptedIds } = filterTaskListWithFocus([done, todo], sf({ statusMode: "plan" }), lf(), "task-todo");
    expect(exemptedIds.size).toBe(0);
  });
});

describe("filterTaskList — a done occurrence under the Plan preset", () => {
  // The Plan View reads through this filter: a done Habit root planned into this morning is kept
  // or dropped exactly as a stored Task planned there and done would be.
  it("keeps or drops a done root occurrence exactly as it does a done stored Task", () => {
    const planned = { start_id: testKey(1), end_id: testKey(1) };
    const stored = row({ node: n("task-1", "task", { status: "done", plan: planned }), scopeTokens: ["planned"] });
    const root = row({
      node: n("habit-root", "task", { ...occurrenceRow({ itemType: "flow_root" }), status: "done", plan: planned }),
      scopeTokens: ["planned"],
    });
    const modes: StatusMode[] = ["plan", "all"];
    for (const statusMode of modes) {
      const kept = filterTaskList([stored, root], sf({ statusMode }), lf()).map((r) => r.node.id);
      expect(kept.includes("habit-root")).toBe(kept.includes("task-1"));
    }
  });
});
