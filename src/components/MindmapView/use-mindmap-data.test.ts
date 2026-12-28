import { describe, it, expect, vi, beforeEach } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { invokedCommands } from "@/test/command-mock";
import { renderHook, waitFor, act } from "@testing-library/react";
import { buildTree, useMindmapData, decorateIterationRoots } from "./use-mindmap-data";
import { occurrenceOrigin, occurrenceRow } from "@/test/occurrence";
import type { RowId } from "@/api/node-id";
import { useScopeLabels } from "@/hooks/use-scope-labels";
import type { Domain } from "@/api/domains";
import type { Goal } from "@/api/goals";
import type { Task } from "@/api/tasks";
import type { Info } from "@/api/infos";
import type { Expectation } from "@/api/expectations";
import type { Flow, FlowGoal, FlowTask } from "@/api/flows";
import type { MindmapLoad } from "@/api/mindmap";
import type { MindmapNode } from "@/utils/tree-layout";
import { isNodeBlocked } from "@/utils/tree-layout";
import { useMindmapStore } from "@/stores/use-mindmap-store";
import { usePendingWritesStore } from "@/stores/use-pending-writes-store";
import { useAgentActivityStore } from "@/stores/use-agent-activity-store";
import { currentBoard } from "@/test/current-board";
import { storedRowId } from "@/test/stored-id";
import { findNode, collectSearchableNodes } from "@/utils/mindmap-tree";
import { DEFAULT_FILTER, isArchived, isExcludedArchived } from "@/utils/filter-tree";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

// A stable object reference, matching the real hook's `useMemo` — an inline object literal would
// be a fresh reference every render, breaking the `useCallback([scopeLabels])` deps in the hook
// under test and looping its `useEffect(() => { void load(); }, [load])` forever.
const STUB_SCOPE_LABELS = {
  unscoped: "Unscoped",
  unplanned: "Unplanned",
  week: (n: number) => `W${n}`,
  month: (m: number) => ["Jan", "Feb", "Mar", "Apr", "May", "June"][m - 1] ?? "M",
  season: (name: string) => name,
  duration: (count: number, kind: string) => `${count} ${kind}`,
};

vi.mock("@/hooks/use-scope-labels", () => ({
  useScopeLabels: () => STUB_SCOPE_LABELS,
}));

// --- Fixture helpers ---

function mkDomain(overrides: Partial<Domain> = {}): Domain {
  return {
    id: storedRowId(1), title: "Domain", description: null, subtype: "aspect",
    parent_id: null, color: null, status: null, knowledge_base_directory: null, position: 0, is_private: false,
    ...overrides,
  };
}

function mkGoal(overrides: Partial<Goal> = {}): Goal {
  return {
    id: storedRowId(1), title: "Goal", parent_type: "domain", parent_id: storedRowId(1),
    status: "active", time_scope: null, on_scope_exit: null, tag_ids: [], position: 0, is_private: false,
    ...overrides,
  };
}

function mkTask(overrides: Partial<Task> = {}): Task {
  return {
    id: storedRowId(1), title: "Task", parent_type: "goal", parent_id: storedRowId(1),
    status: { kind: "ordinary", status: "todo" }, delegate_to: null, agentic: null, asynchronous: false, time_scope: null, on_scope_exit: null, plan: null, archival: "live", tag_ids: [], position: 0, is_private: false,
    ...overrides,
  };
}

function mkInfo(overrides: Partial<Info> = {}): Info {
  return {
    id: storedRowId(1), body: "Note", details: null, parent_type: "task", parent_id: storedRowId(1), position: 0, is_private: false,
    ...overrides,
  };
}

function mkFlow(overrides: Partial<Flow> = {}): Flow {
  return {
    id: storedRowId(1), title: "Flow", instance_type: "task", parent_type: "domain", parent_id: storedRowId(1),
    target_type: null, target_id: null, flow_duration_n: 1, flow_duration_kind: "week",
    flow_window_part: null, flow_window_time_start: null, flow_window_time_end: null,
    is_habit: false, archived_on: null, root_plan_kind: null, root_plan_start: null, root_plan_end: null,
    verdict_window_n: null, verdict_window_kind: null,
    position: 0, is_private: false,
    ...overrides,
  };
}

// --- buildTree unit tests ---

describe("buildTree", () => {
  it("returns virtual root with no children when all inputs are empty", () => {
    const root = buildTree([], [], [], []);
    expect(root.id).toBe("root");
    expect(root.title).toBe("Arlesh");
    expect(root.children).toHaveLength(0);
  });

  // Node ids are frozen as spelled (Arlesh-z7n): tab state persisted before rowId existed —
  // selection, collapse, subtree root — names nodes by these strings and must still find them.
  it("keeps every id spelled as before, and carries the row it draws as rowId", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const goal = mkGoal({ id: storedRowId(4), parent_type: "domain", parent_id: storedRowId(1) });
    const task = mkTask({ id: storedRowId(9), parent_type: "goal", parent_id: storedRowId(4) });
    const info = mkInfo({ id: storedRowId(2), parent_type: "task", parent_id: storedRowId(9) });
    const flow = mkFlow({ id: storedRowId(3), parent_type: "domain", parent_id: storedRowId(1) });
    const flowGoal = { id: storedRowId(6), flow_id: storedRowId(3), title: "M", parent_type: "flow", parent_id: storedRowId(3), position: 0, is_private: false };
    const flowTask = { id: storedRowId(7), flow_id: storedRowId(3), title: "S", parent_type: "flow_goal", parent_id: storedRowId(6), position: 0, is_private: false };
    const root = buildTree([aspect], [goal], [task], [info], [], [flow], [flowGoal], [flowTask]);

    const drawn = new Map<string, RowId | undefined>();
    const visit = (node: MindmapNode): void => {
      drawn.set(node.id, node.rowId);
      node.children.forEach(visit);
    };
    visit(root);
    expect(Object.fromEntries(drawn)).toEqual({
      root: undefined,
      [`domain-${storedRowId(1)}`]: storedRowId(1), [`goal-${storedRowId(4)}`]: storedRowId(4), [`task-${storedRowId(9)}`]: storedRowId(9), [`info-${storedRowId(2)}`]: storedRowId(2),
      [`flow-${storedRowId(3)}`]: storedRowId(3), [`flowgoal-${storedRowId(6)}`]: storedRowId(6), [`flowtask-${storedRowId(7)}`]: storedRowId(7),
    });
  });

  it("draws a Compound Task's derived block among its virtual blockers, never as a stored reason", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const task = mkTask({ id: storedRowId(1), parent_type: "domain", parent_id: storedRowId(1), compound: true });
    const root = buildTree(
      [aspect], [], [task], [], [], [], [], [], [], [],
      [{ owner_type: "task", owner_id: storedRowId(1), reason: "All open sub-items are blocked", position: 0, derived: "compound" }],
      [], [], [], (title) => title, (title) => title, "Sub-items all blocked",
    );
    const node = root.children[0]?.children.find((n) => n.id === `task-${storedRowId(1)}`);
    expect(node?.compoundBlocked).toBe(true);
    expect(node?.blockReasons).toEqual([]);
    expect(node?.virtualBlockers).toEqual(["Sub-items all blocked"]);
  });

  it("draws a Habit cooldown's derived block as a virtual blocker that names when it lifts", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const task = mkTask({ id: storedRowId(1), parent_type: "domain", parent_id: storedRowId(1) });
    const root = buildTree(
      [aspect], [], [task], [], [], [], [], [], [], [],
      [{
        owner_type: "task", owner_id: storedRowId(1), reason: "Cooling down until Mon 2026-10-05 02:00", position: 0,
        derived: "cooldown", until: "2026-10-05T02:00:00",
      }],
      [], [], [], (title) => title, (title) => title, "compound", "capacity", (until) => `cool ${until}`,
    );
    const node = root.children[0]?.children.find((n) => n.id === `task-${storedRowId(1)}`);
    expect(node?.coolingUntil).toBe("2026-10-05T02:00:00");
    expect(node?.blockReasons).toEqual([]);
    expect(node?.virtualBlockers).toEqual(["cool 2026-10-05T02:00:00"]);
  });

  it("carries a task's stored Backlog state onto its node", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const aside = mkTask({ id: storedRowId(1), parent_type: "domain", parent_id: storedRowId(1), archival: "backlog" });
    const live = mkTask({ id: storedRowId(2), parent_type: "domain", parent_id: storedRowId(1), archival: "live" });
    const root = buildTree([aspect], [], [aside, live], []);
    const tasks = root.children[0]?.children ?? [];
    expect(tasks.find((n) => n.id === `task-${storedRowId(1)}`)?.backlogged).toBe(true);
    expect(tasks.find((n) => n.id === `task-${storedRowId(2)}`)?.backlogged).toBe(false);
  });

  it("places aspect-subtype domains as direct children of root", () => {
    const root = buildTree([mkDomain({ subtype: "aspect" })], [], [], []);
    expect(root.children).toHaveLength(1);
    expect(root.children[0]?.id).toBe(`domain-${storedRowId(1)}`);
    expect(root.children[0]?.kind).toBe("aspect");
  });

  it("does not place non-aspect root domains as children of virtual root", () => {
    const domain = mkDomain({ subtype: "domain", parent_id: null });
    const root = buildTree([domain], [], [], []);
    // Only aspects are listed as root children
    expect(root.children).toHaveLength(0);
  });

  it("wires a child domain to its parent domain", () => {
    const parent = mkDomain({ id: storedRowId(1), subtype: "aspect", parent_id: null });
    const child = mkDomain({ id: storedRowId(2), subtype: "project", parent_id: storedRowId(1), title: "Child" });
    const root = buildTree([parent, child], [], [], []);
    expect(root.children[0]?.children[0]?.id).toBe(`domain-${storedRowId(2)}`);
    expect(root.children[0]?.children[0]?.kind).toBe("project");
  });

  it("wires a goal to its domain parent", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const goal = mkGoal({ id: storedRowId(1), parent_type: "domain", parent_id: storedRowId(1) });
    const root = buildTree([aspect], [goal], [], []);
    expect(root.children[0]?.children[0]?.id).toBe(`goal-${storedRowId(1)}`);
    expect(root.children[0]?.children[0]?.kind).toBe("goal");
  });

  it("wires a goal to a goal parent", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const parentGoal = mkGoal({ id: storedRowId(1), parent_type: "domain", parent_id: storedRowId(1) });
    const childGoal = mkGoal({ id: storedRowId(2), title: "Sub-goal", parent_type: "goal", parent_id: storedRowId(1) });
    const root = buildTree([aspect], [parentGoal, childGoal], [], []);
    const goalNode = root.children[0]?.children[0];
    expect(goalNode?.id).toBe(`goal-${storedRowId(1)}`);
    expect(goalNode?.children[0]?.id).toBe(`goal-${storedRowId(2)}`);
  });

  it("wires a task to its goal parent", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const goal = mkGoal({ id: storedRowId(1), parent_type: "domain", parent_id: storedRowId(1) });
    const task = mkTask({ id: storedRowId(1), parent_type: "goal", parent_id: storedRowId(1) });
    const root = buildTree([aspect], [goal], [task], []);
    expect(root.children[0]?.children[0]?.children[0]?.id).toBe(`task-${storedRowId(1)}`);
  });

  it("wires a task to its domain parent", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const task = mkTask({ id: storedRowId(1), parent_type: "project", parent_id: storedRowId(1) });
    const root = buildTree([aspect], [], [task], []);
    expect(root.children[0]?.children[0]?.id).toBe(`task-${storedRowId(1)}`);
  });

  it("wires a task to a task parent", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const parentTask = mkTask({ id: storedRowId(1), parent_type: "project", parent_id: storedRowId(1) });
    const childTask = mkTask({ id: storedRowId(2), parent_type: "task", parent_id: storedRowId(1) });
    const root = buildTree([aspect], [], [parentTask, childTask], []);
    const taskNode = root.children[0]?.children[0];
    expect(taskNode?.id).toBe(`task-${storedRowId(1)}`);
    expect(taskNode?.children[0]?.id).toBe(`task-${storedRowId(2)}`);
  });

  it("wires an info node to its task parent", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const task = mkTask({ id: storedRowId(1), parent_type: "project", parent_id: storedRowId(1) });
    const info = mkInfo({ id: storedRowId(1), parent_type: "task", parent_id: storedRowId(1) });
    const root = buildTree([aspect], [], [task], [info]);
    const taskNode = root.children[0]?.children[0];
    expect(taskNode?.children[0]?.id).toBe(`info-${storedRowId(1)}`);
    expect(taskNode?.children[0]?.kind).toBe("info");
  });

  it("wires an info node to its goal parent", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const goal = mkGoal({ id: storedRowId(1), parent_type: "domain", parent_id: storedRowId(1) });
    const info = mkInfo({ id: storedRowId(1), parent_type: "goal", parent_id: storedRowId(1) });
    const root = buildTree([aspect], [goal], [], [info]);
    const goalNode = root.children[0]?.children[0];
    expect(goalNode?.children[0]?.id).toBe(`info-${storedRowId(1)}`);
  });

  it("wires an info node to another info node parent", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const task = mkTask({ id: storedRowId(1), parent_type: "project", parent_id: storedRowId(1) });
    const parentInfo = mkInfo({ id: storedRowId(1), parent_type: "task", parent_id: storedRowId(1) });
    const childInfo = mkInfo({ id: storedRowId(2), parent_type: "info", parent_id: storedRowId(1), body: "Child note" });
    const root = buildTree([aspect], [], [task], [parentInfo, childInfo]);
    const taskNode = root.children[0]?.children[0];
    const infoNode = taskNode?.children[0];
    expect(infoNode?.id).toBe(`info-${storedRowId(1)}`);
    expect(infoNode?.children[0]?.id).toBe(`info-${storedRowId(2)}`);
  });

  it("wires an info node to a domain parent (aspect/domain/project)", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const info = mkInfo({ id: storedRowId(1), parent_type: "aspect", parent_id: storedRowId(1) });
    const root = buildTree([aspect], [], [], [info]);
    expect(root.children[0]?.children[0]?.id).toBe(`info-${storedRowId(1)}`);
  });

  it("sets title of info nodes from their body field", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const info = mkInfo({ id: storedRowId(1), body: "My note text", parent_type: "aspect", parent_id: storedRowId(1) });
    const root = buildTree([aspect], [], [], [info]);
    expect(root.children[0]?.children[0]?.title).toBe("My note text");
  });

  it("stores goal status and its ordered block reasons on the node", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const goal = mkGoal({ id: storedRowId(1), status: "frozen", parent_type: "domain", parent_id: storedRowId(1) });
    const root = buildTree([aspect], [goal], [], [], [], [], [], [], [], [], [
      { owner_type: "goal", owner_id: storedRowId(1), reason: "waiting on X", position: 0 },
      { owner_type: "goal", owner_id: storedRowId(1), reason: "needs sign-off", position: 1 },
    ]);
    const goalNode = root.children[0]?.children[0];
    expect(goalNode?.status).toBe("frozen");
    expect(goalNode?.blockReasons).toEqual(["waiting on X", "needs sign-off"]);
  });

  it("names a dependency the backend says blocks a task by its short id, and carries the short id on its node", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const blocker = mkTask({ id: storedRowId(2), title: "Dep", status: { kind: "ordinary", status: "in_progress" }, parent_type: "project", parent_id: storedRowId(1) });
    const blocked = mkTask({ id: storedRowId(3), title: "Waiter", parent_type: "project", parent_id: storedRowId(1) });
    const root = buildTree(
      [aspect], [], [blocker, blocked], [], [], [], [], [], [], [], [],
      [{ task_id: storedRowId(3), dependency_type: "task", dependency_id: storedRowId(2) }],
      [], [], (title) => title, (title) => title, "compound", "capacity", (until) => until,
      { [`task-${storedRowId(2)}`]: "6f3", [`task-${storedRowId(3)}`]: "a1c" }, new Map(),
      { [`task-${storedRowId(3)}`]: { dependency_blocks: [{ kind: "task", id: storedRowId(2), short_id: "6f3", title: "Dep" }] } },
    );
    const tasks = root.children[0]?.children ?? [];
    expect(tasks.find((c) => c.id === `task-${storedRowId(3)}`)?.virtualBlockers).toEqual(["Blocked by task 6f3 (Dep)"]);
    expect(tasks.find((c) => c.id === `task-${storedRowId(2)}`)?.shortId).toBe("6f3");
  });

  it("draws each dependency block the backend sends, with the target's node id Start's gate reads", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const blocked = mkTask({ id: storedRowId(3), title: "Waiter", parent_type: "project", parent_id: storedRowId(1) });
    const root = buildTree(
      [aspect], [], [blocked], [], [], [], [], [], [], [], [], [], [], [],
      (title) => title, (title) => title, "compound", "capacity", (until) => until, {}, new Map(),
      {
        [`task-${storedRowId(3)}`]: {
          dependency_blocks: [
            { kind: "task", id: storedRowId(2), title: "Dep" },
            { kind: "goal", id: storedRowId(7), title: "Aim" },
          ],
        },
      },
    );
    const node = root.children[0]?.children.find((c) => c.id === `task-${storedRowId(3)}`);
    expect(node?.virtualBlockers).toEqual([`Blocked by task ${storedRowId(2)} (Dep)`, `Blocked by goal ${storedRowId(7)} (Aim)`]);
    expect(node?.blockingDependencyIds).toEqual([`task-${storedRowId(2)}`, `goal-${storedRowId(7)}`]);
  });

  it("draws the agent capacity lock's derived reason as a virtual blocker, in its own words", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const task = mkTask({ id: storedRowId(3), title: "Agent work", parent_type: "project", parent_id: storedRowId(1) });
    const root = buildTree([aspect], [], [task], [], [], [], [], [], [], [], [
      { owner_type: "task", owner_id: storedRowId(3), reason: "waiting on review", position: 0 },
      { owner_type: "task", owner_id: storedRowId(3), reason: "Agents at capacity", position: 1, derived: "agent_capacity" },
    ], [], [], [], (title) => title, (title) => title, "COMPOUND", "LOCKED");
    const node = root.children[0]?.children.find((c) => c.id === `task-${storedRowId(3)}`);
    expect(node?.blockReasons).toEqual(["waiting on review"]);
    expect(node?.virtualBlockers).toEqual(["LOCKED"]);
    expect(node?.capacityBlocked).toBe(true);
    expect(node !== undefined && isNodeBlocked(node)).toBe(true);
  });

  it("draws no dependency block the backend does not send, whatever the edges say", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const blocker = mkTask({ id: storedRowId(2), title: "Dep", status: { kind: "ordinary", status: "in_progress" }, parent_type: "project", parent_id: storedRowId(1) });
    const blocked = mkTask({ id: storedRowId(3), title: "Waiter", parent_type: "project", parent_id: storedRowId(1) });
    const root = buildTree([aspect], [], [blocker, blocked], [], [], [], [], [], [], [], [], [
      { task_id: storedRowId(3), dependency_type: "task", dependency_id: storedRowId(2) },
    ]);
    const node = root.children[0]?.children.find((c) => c.id === `task-${storedRowId(3)}`);
    expect(node?.virtualBlockers).toEqual([]);
    expect(node?.blockingDependencyIds).toBeUndefined();
  });

  it("stamps what a node inherits, its open question and whether it expired off the backend's facts", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const task = mkTask({ id: storedRowId(3), title: "Agent work", parent_type: "project", parent_id: storedRowId(1) });
    const scope = { start_id: { kind: "day", date: "2026-10-03" }, end_id: { kind: "day", date: "2026-10-03" } } as const;
    const root = buildTree(
      [aspect], [], [task], [], [], [], [], [], [], [], [], [], [], [],
      (title) => title, (title) => title, "compound", "capacity", (until) => until, {}, new Map(),
      { [`task-${storedRowId(3)}`]: { inherited_agentic: true, inherited_time_scope: scope, open_question: storedRowId(9), open_questions: [storedRowId(9)] } },
    );
    const node = root.children[0]?.children.find((c) => c.id === `task-${storedRowId(3)}`);
    expect(node?.inheritedAgentic).toBe(true);
    expect(node?.inheritedTimeScope).toEqual(scope);
    expect(node?.openQuestionIds).toEqual([storedRowId(9)]);
  });

  it("draws a staged answer on its wait and the staged questions on the Task, off the load", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const task = mkTask({ id: storedRowId(3), title: "Agent work", parent_type: "project", parent_id: storedRowId(1) });
    const question: Expectation = {
      id: storedRowId(9), title: "Colour?", parent_type: "task", parent_id: storedRowId(3), status: "pending", archival: "live",
      time_scope: null, tag_ids: [], position: 0, is_private: false, agentic: true, question: true,
    };
    const draft = { wait_id: storedRowId(9), answer: "blue", verdict: null, saved_at: "2026-11-21T09:00:00" };
    const root = buildTree(
      [aspect], [], [task], [], [], [], [], [], [], [], [], [], [], [question],
      (title) => title, (title) => title, "compound", "capacity", (until) => until, {}, new Map(),
      { [`task-${storedRowId(3)}`]: { open_questions: [storedRowId(9)], staged_questions: [storedRowId(9)] } },
      [], [], [draft],
    );
    const node = root.children[0]?.children.find((c) => c.id === `task-${storedRowId(3)}`);
    expect(node?.stagedQuestionIds).toEqual([storedRowId(9)]);
    expect(node?.agentWaits?.[0]?.agentWaiting?.draft).toEqual({ answer: "blue", verdict: null });
  });

  it("stores task tag_ids on the node", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const task = mkTask({ id: storedRowId(1), tag_ids: [storedRowId(3), storedRowId(7)], parent_type: "project", parent_id: storedRowId(1) });
    const root = buildTree([aspect], [], [task], []);
    expect(root.children[0]?.children[0]?.tagIds).toEqual([storedRowId(3), storedRowId(7)]);
  });

  it("sorts children by position so mixed-type siblings respect insertion order", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const goal = mkGoal({ id: storedRowId(1), parent_type: "domain", parent_id: storedRowId(1), position: 2 });
    const task = mkTask({ id: storedRowId(1), parent_type: "project", parent_id: storedRowId(1), position: 0 });
    const root = buildTree([aspect], [goal], [task], []);
    const children = root.children[0]?.children ?? [];
    expect(children[0]?.id).toBe(`task-${storedRowId(1)}`);
    expect(children[1]?.id).toBe(`goal-${storedRowId(1)}`);
  });

  it("sorts aspect root children by position", () => {
    const a1 = mkDomain({ id: storedRowId(1), subtype: "aspect", position: 5 });
    const a2 = mkDomain({ id: storedRowId(2), subtype: "aspect", title: "Second", position: 1 });
    const root = buildTree([a1, a2], [], [], []);
    expect(root.children[0]?.id).toBe(`domain-${storedRowId(2)}`);
    expect(root.children[1]?.id).toBe(`domain-${storedRowId(1)}`);
  });

  it("propagates aspect color to non-aspect domain children", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect", color: "#3af" });
    const child = mkDomain({ id: storedRowId(2), subtype: "project", parent_id: storedRowId(1), title: "Project" });
    const root = buildTree([aspect, child], [], [], []);
    const childNode = root.children[0]?.children[0];
    expect(childNode?.color).toBe("#3af");
  });

  it("keeps the aspect node's own color (propagation does not overwrite the source)", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect", color: "#3af" });
    const root = buildTree([aspect], [], [], []);
    expect(root.children[0]?.color).toBe("#3af");
  });

  it("maps tag subtype to tag kind on the node", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const tag = mkDomain({ id: storedRowId(2), subtype: "tag", parent_id: storedRowId(1), title: "Tag", color: null });
    const root = buildTree([aspect, tag], [], [], []);
    const tagNode = root.children[0]?.children[0];
    expect(tagNode?.kind).toBe("tag");
  });

  it("wires flow items under their flow with cycles, deps, and the flow's scope", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const flow = { id: storedRowId(5), title: "Feature", instance_type: "task" as const, parent_type: "aspect", parent_id: storedRowId(1), target_type: null, target_id: null, flow_duration_n: 2, flow_duration_kind: "week", flow_window_part: null, flow_window_time_start: null, flow_window_time_end: null, is_habit: false, archived_on: null, root_plan_kind: null, root_plan_start: null, root_plan_end: null, verdict_window_n: null, verdict_window_kind: null, position: 0, is_private: false };
    const specify = { id: storedRowId(1), flow_id: storedRowId(5), title: "Specify", parent_type: "flow", parent_id: storedRowId(5), blocked_reason: null, position: 0, is_private: false };
    const implement = { id: storedRowId(2), flow_id: storedRowId(5), title: "Implement", parent_type: "flow", parent_id: storedRowId(5), blocked_reason: null, position: 1, is_private: false };
    const cycle = { id: storedRowId(1), flow_id: storedRowId(5), item_type: "flow_task" as const, item_id: storedRowId(1), scope_kind: "day", scope_index: 3, plan_kind: null, plan_start: null, plan_end: null, position: 0 };
    const dep = { id: storedRowId(1), flow_id: storedRowId(5), dependent_type: "flow_task" as const, dependent_id: storedRowId(2), depends_on_type: "flow_task" as const, depends_on_id: storedRowId(1) };

    const root = buildTree([aspect], [], [], [], [], [flow], [], [specify, implement], [cycle], [dep]);
    const flowNode = root.children[0]?.children[0];
    expect(flowNode?.kind).toBe("flow");
    const items = flowNode?.children ?? [];
    expect(items.map((n) => n.id)).toEqual([`flowtask-${storedRowId(1)}`, `flowtask-${storedRowId(2)}`]);

    const specifyNode = items.find((n) => n.id === `flowtask-${storedRowId(1)}`);
    expect(specifyNode?.flowItem?.flowScopeKind).toBe("week");
    expect(specifyNode?.flowItem?.cycles).toEqual([
      { scopeKind: "day", scopeIndex: 3, planKind: null, planStart: null, planEnd: null },
    ]);

    const implementNode = items.find((n) => n.id === `flowtask-${storedRowId(2)}`);
    expect(implementNode?.flowItem?.dependsOn).toEqual([{ type: "flow_task", id: storedRowId(1) }]);
  });

  it("wires Commitment and wait items under their in-flow parents with their own fields", () => {
    const aspect = mkDomain({ id: storedRowId(1), subtype: "aspect" });
    const flow = { id: storedRowId(5), title: "Routine", instance_type: "task" as const, parent_type: "aspect", parent_id: storedRowId(1), target_type: null, target_id: null, flow_duration_n: 1, flow_duration_kind: "week", flow_window_part: null, flow_window_time_start: null, flow_window_time_end: null, is_habit: false, archived_on: null, root_plan_kind: null, root_plan_start: null, root_plan_end: null, verdict_window_n: null, verdict_window_kind: null, position: 0, is_private: false };
    const promise = { id: storedRowId(3), flow_id: storedRowId(5), title: "Asleep by 23:00", parent_type: "flow", parent_id: storedRowId(5), position: 0, is_private: false, verdict_window: { n: 2, kind: "day" } };
    const wait = { id: storedRowId(4), flow_id: storedRowId(5), title: "Coach replies", parent_type: "flow_commitment", parent_id: storedRowId(3), position: 0, is_private: false, check_every: { n: 1, kind: "day" }, first_check: { kind: "day", index: 3 } };

    const root = buildTree(
      [aspect], [], [], [], [], [flow], [], [], [], [], [], [], [], [], undefined, undefined,
      undefined, undefined, undefined, undefined, undefined, undefined, [promise], [wait],
    );
    const promiseNode = root.children[0]?.children[0]?.children[0];
    expect(promiseNode?.id).toBe(`flowcommitment-${storedRowId(3)}`);
    expect(promiseNode?.kind).toBe("flow_commitment");
    expect(promiseNode?.flowItem?.verdictWindow).toEqual({ n: 2, kind: "day" });
    const waitNode = promiseNode?.children[0];
    expect(waitNode?.id).toBe(`flowexpectation-${storedRowId(4)}`);
    expect(waitNode?.flowItem?.checkEvery).toEqual({ n: 1, kind: "day" });
    expect(waitNode?.flowItem?.firstCheck).toEqual({ kind: "day", index: 3 });
  });
});

// --- useMindmapData hook integration ---

// The hook makes exactly one fetch — `load_mindmap` — so the stub builds the whole envelope
// rather than answering thirteen list commands. `overrides` names the fields a test cares about;
// everything else is empty. (`habits` defaults to one loaded, empty entry per flow, which is what
// the backend returns for a flow with no recurrence.)
function mindmapEnvelope(overrides: Partial<MindmapLoad> = {}): MindmapLoad {
  const flows = overrides.flows ?? [];
  return {
    domains: [], goals: [], tasks: [], commitments: [], expectations: [], infos: [], flows: [],
    flow_goals: [], flow_tasks: [], flow_commitments: [], flow_expectations: [], flow_cycles: [], flow_dependencies: [],
    block_reasons: [], task_dependencies: [], flow_instance_nodes: [], lifecycles: [],
    habits: flows.map((flow) => ({
      flow_id: flow.id,
      flow_title: flow.title,
      result: { outcome: "loaded" as const },
    })),
    ...overrides,
  };
}

/** The list a test supplied for `command`, or `fallback` when it did not name that command. */
function listExtra<T>(extras: Record<string, unknown>, command: string, fallback: T[]): T[] {
  const supplied = extras[command];
  return Array.isArray(supplied) ? supplied : fallback;
}

describe("useMindmapData", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useMindmapStore.getState().clearToast();
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === "load_mindmap") return Promise.resolve(currentBoard(mindmapEnvelope()));
      return Promise.resolve(null);
    });
  });

  it("starts in loading state and resolves to the built tree", async () => {
    const { result } = renderHook(() => useMindmapData());
    expect(result.current.isLoading).toBe(true);
    await waitFor(() => expect(result.current.isLoading).toBe(false));
    expect(result.current.error).toBeNull();
    expect(result.current.tree.id).toBe("root");
  });

  it("populates the tree from API data on mount", async () => {
    const aspect: Domain = mkDomain({ id: storedRowId(1), subtype: "aspect", title: "Work" });
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === "load_mindmap") return Promise.resolve(currentBoard(mindmapEnvelope({ domains: [aspect] })));
      return Promise.resolve(null);
    });
    const { result } = renderHook(() => useMindmapData());
    await waitFor(() => expect(result.current.isLoading).toBe(false));
    expect(result.current.tree.children[0]?.title).toBe("Work");
  });

  it("sets error when an API call fails", async () => {
    vi.mocked(invoke).mockRejectedValue(new Error("backend down"));
    const { result } = renderHook(() => useMindmapData());
    await waitFor(() => expect(result.current.isLoading).toBe(false));
    expect(result.current.error).toBe("backend down");
  });

  it("fetches the whole mindmap, which nodes the MCP can see included, in a single round trip", async () => {
    const { result } = renderHook(() => useMindmapData());
    await waitFor(() => expect(result.current.isLoading).toBe(false));
    // The Gesture the wrapper opens around it is protocol, not a round trip for data.
    expect(invokedCommands()).toEqual(["load_mindmap"]);
  });

  it("stamps the nodes the MCP can see with the root the board says they are seen through", async () => {
    const aspect: Domain = mkDomain({ id: storedRowId(1), subtype: "aspect", title: "Growth" });
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === "load_mindmap") {
        return Promise.resolve(currentBoard(mindmapEnvelope({ domains: [aspect], facts: { [`domain-${storedRowId(1)}`]: { mcp_visible_via: "Growth" } } })));
      }
      return Promise.resolve(undefined);
    });
    const { result } = renderHook(() => useMindmapData());
    await waitFor(() => expect(result.current.isLoading).toBe(false));

    expect(result.current.tree.children[0]?.mcpVisibleVia).toBe("Growth");
  });

  it("reads the agents' activity off the load", async () => {
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === "load_mindmap") {
        return Promise.resolve(currentBoard(mindmapEnvelope({ agent_activity: { review: 1, waits: 2, on_agent: 3 } })));
      }
      return Promise.resolve(undefined);
    });
    const { result } = renderHook(() => useMindmapData());
    await waitFor(() => expect(result.current.isLoading).toBe(false));

    expect(useAgentActivityStore.getState().activity).toEqual({ review: 1, waits: 2, onAgent: 3, staged: 0 });
  });

  it("surfaces the flow whose habit iterations failed as a load condition instead of silently emptying it", async () => {
    const flow = mkFlow({ id: storedRowId(7), title: "Standup" });
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === "load_mindmap") {
        return Promise.resolve(currentBoard(
          mindmapEnvelope({
            flows: [flow],
            habits: [
              {
                flow_id: storedRowId(7),
                flow_title: "Standup",
                result: { outcome: "failed", message: "a habit requires a scoped flow" },
              },
            ],
          }),
        ));
      }
      return Promise.resolve(null);
    });

    const { result } = renderHook(() => useMindmapData());
    await waitFor(() => expect(result.current.isLoading).toBe(false));

    // The load still succeeds — one bad flow does not blank the mindmap.
    expect(result.current.error).toBeNull();
    // This is a load condition (background, node-agnostic), not a `pendingToast` (anchored,
    // user-caused) — a failed derivation means the tree is currently showing wrong data, which
    // calls for a persistent banner rather than a toast anchored on a node the user never touched.
    expect(useMindmapStore.getState().pendingToast).toBeNull();
    expect(result.current.loadCondition.failedFlows).toEqual([{ id: storedRowId(7), title: "Standup" }]);
  });

  it("lists every failed flow, not just the first, when several fail", async () => {
    const flows = [mkFlow({ id: storedRowId(7), title: "Standup" }), mkFlow({ id: storedRowId(8), title: "Retro" })];
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === "load_mindmap") {
        return Promise.resolve(currentBoard(
          mindmapEnvelope({
            flows,
            habits: flows.map((flow) => ({
              flow_id: flow.id,
              flow_title: flow.title,
              result: { outcome: "failed" as const, message: "nope" },
            })),
          }),
        ));
      }
      return Promise.resolve(null);
    });

    const { result } = renderHook(() => useMindmapData());
    await waitFor(() => expect(result.current.isLoading).toBe(false));

    expect(result.current.loadCondition.failedFlows).toEqual([
      { id: storedRowId(7), title: "Standup" },
      { id: storedRowId(8), title: "Retro" },
    ]);
  });

  it("reports no load condition when every flow loads", async () => {
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === "load_mindmap") {
        return Promise.resolve(currentBoard(mindmapEnvelope({ flows: [mkFlow({ id: storedRowId(7), title: "Standup" })] })));
      }
      return Promise.resolve(null);
    });

    const { result } = renderHook(() => useMindmapData());
    await waitFor(() => expect(result.current.isLoading).toBe(false));

    expect(result.current.loadCondition.failedFlows).toEqual([]);
  });

  it("names a commitment habit whose template holds a goal item, whose iterations it cannot draw", async () => {
    // Its derivation did not fail — the backend has nothing to object to until someone starts it.
    // The frontend refuses to draw a Goal under a Commitment, so it says which habit went missing.
    const nightly = mkFlow({ id: storedRowId(7), title: "Asleep by 23:00", instance_type: "commitment", is_habit: true, archived_on: null });
    const milestone: FlowGoal = { id: storedRowId(9), flow_id: storedRowId(7), title: "Milestone", parent_type: "flow", parent_id: storedRowId(7), position: 0, is_private: false };
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === "load_mindmap") {
        return Promise.resolve(currentBoard(mindmapEnvelope({ flows: [nightly], flow_goals: [milestone] })));
      }
      return Promise.resolve(null);
    });

    const { result } = renderHook(() => useMindmapData());
    await waitFor(() => expect(result.current.isLoading).toBe(false));

    expect(result.current.loadCondition.failedFlows).toEqual([]);
    expect(result.current.loadCondition.unrenderableCommitmentFlows).toEqual([
      { id: storedRowId(7), title: "Asleep by 23:00" },
    ]);
  });

  it("clears a previously reported load condition once a subsequent load has no failures", async () => {
    const flow = mkFlow({ id: storedRowId(7), title: "Standup" });
    let habits: MindmapLoad["habits"] = [
      { flow_id: storedRowId(7), flow_title: "Standup", result: { outcome: "failed", message: "nope" } },
    ];
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === "load_mindmap") return Promise.resolve(currentBoard(mindmapEnvelope({ flows: [flow], habits })));
      return Promise.resolve(null);
    });

    const { result } = renderHook(() => useMindmapData());
    await waitFor(() => expect(result.current.isLoading).toBe(false));
    expect(result.current.loadCondition.failedFlows).toEqual([{ id: storedRowId(7), title: "Standup" }]);

    habits = [{ flow_id: storedRowId(7), flow_title: "Standup", result: { outcome: "loaded" } }];
    await act(async () => {
      await result.current.settle();
    });

    expect(result.current.loadCondition.failedFlows).toEqual([]);
  });
});

// --- useMindmapData mutation tests ---

describe("useMindmapData — mutations", () => {
  const ASPECT = mkDomain({ id: storedRowId(1), subtype: "aspect", title: "Work" });
  const GOAL = mkGoal({ id: storedRowId(1), parent_type: "domain", parent_id: storedRowId(1), title: "Ship MVP" });
  const TASK = mkTask({ id: storedRowId(1), parent_type: "goal", parent_id: storedRowId(1), title: "Write code", position: 0 });
  const TASK2 = mkTask({ id: storedRowId(2), parent_type: "goal", parent_id: storedRowId(1), title: "Review PR", position: 1 });

  /**
   * Stubs `invoke`. `extras` is still keyed by the command a test is thinking of — the thirteen
   * list commands now land in the single `load_mindmap` envelope rather than answering on their
   * own, and everything else (`create_goal`, `delete_domain`, …) is returned as before.
   */
  function setupInvoke(extras: Record<string, unknown> = {}) {
    const envelope = mindmapEnvelope({
      domains: listExtra(extras, "list_domains", [ASPECT]),
      goals: listExtra(extras, "list_goals", [GOAL]),
      tasks: listExtra(extras, "list_tasks", [TASK, TASK2]),
      infos: listExtra(extras, "list_infos", []),
      flows: listExtra(extras, "list_flows", []),
      flow_goals: listExtra(extras, "list_all_flow_goals", []),
      flow_tasks: listExtra(extras, "list_all_flow_tasks", []),
      flow_cycles: listExtra(extras, "list_all_flow_cycles", []),
      flow_dependencies: listExtra(extras, "list_all_flow_dependencies", []),
      block_reasons: listExtra(extras, "list_all_block_reasons", []),
      task_dependencies: listExtra(extras, "list_all_task_dependencies", []),
      flow_instance_nodes: listExtra(extras, "list_flow_instance_nodes", []),
      lifecycles: listExtra(extras, "derive_scope_lifecycles", []),
    });
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === "load_mindmap") return Promise.resolve(currentBoard(envelope));
      if (Object.prototype.hasOwnProperty.call(extras, cmd)) return Promise.resolve(extras[cmd]);
      return Promise.resolve(null);
    });
  }

  beforeEach(() => {
    vi.clearAllMocks();
    setupInvoke();
  });

  async function loadedHook() {
    const hook = renderHook(() => useMindmapData());
    await waitFor(() => expect(hook.result.current.isLoading).toBe(false));
    return hook;
  }

  it("reads a Habit's node as archived from its inherited lifecycle, leaving the Habit's own switch off", async () => {
    setupInvoke({
      list_flows: [mkFlow({ id: storedRowId(9), is_habit: true, parent_id: storedRowId(1) })],
      derive_scope_lifecycles: [
        { node_type: "flow", node_id: storedRowId(9), timing: "active", archival: "archived", archival_conflict: false },
      ],
    });
    const { result } = await loadedHook();
    const habit = findNode(result.current.tree, `flow-${storedRowId(9)}`)!;

    expect(isArchived(habit)).toBe(true);
    expect(habit.flow?.isArchived).toBe(false);
    expect(isExcludedArchived(habit, { ...DEFAULT_FILTER, archivedMode: "exclude" })).toBe(true);
    const searchable = collectSearchableNodes(result.current.tree, { skipArchived: true });
    expect(searchable.map((node) => node.id)).not.toContain(habit.id);
  });

  it("stamps a task's own Plan position from its lifecycle, and none on an unplanned one", async () => {
    setupInvoke({
      derive_scope_lifecycles: [
        { node_type: "task", node_id: storedRowId(1), timing: "active", archival: "live", archival_conflict: false, plan_timing: "pending" },
        { node_type: "task", node_id: storedRowId(2), timing: "active", archival: "live", archival_conflict: false },
      ],
    });
    const { result } = await loadedHook();
    const tasks = result.current.tree.children[0]?.children[0]?.children ?? [];
    expect(tasks.find((n) => n.id === `task-${storedRowId(1)}`)?.planTiming).toBe("pending");
    expect(tasks.find((n) => n.id === `task-${storedRowId(2)}`)).toBeDefined();
    expect(tasks.find((n) => n.id === `task-${storedRowId(2)}`)?.planTiming).toBeUndefined();
  });

  describe("reload", () => {
    // MindmapView early-returns a full-screen "Loading…" whenever isLoading is true, which
    // unmounts the whole canvas — losing pan, zoom and DOM focus. `reload` is what every
    // mutation calls afterwards (status toggles, edits, deletes, conversions), so it must
    // refresh in place and never raise the spinner. Only the initial mount may do that.
    it("refreshes without ever raising the loading spinner", async () => {
      setupInvoke();
      const { result } = await loadedHook();

      // The load has to be observably in-flight. With an instantly-resolving mock React batches
      // the spinner on and off into a single render and nothing can see it — but in the real app
      // load_mindmap takes real time, so the spinner renders and MindmapView unmounts the canvas.
      const passthrough = vi.mocked(invoke).getMockImplementation();
      if (passthrough === undefined) throw new Error("invoke mock has no implementation");
      let release = (): void => { throw new Error("gate never armed"); };
      const gate = new Promise<void>((resolve) => { release = resolve; });
      vi.mocked(invoke).mockImplementation(async (cmd, args) => {
        if (cmd === "load_mindmap") await gate;
        return passthrough(cmd, args);
      });

      let pending: Promise<void> = Promise.resolve();
      act(() => { pending = result.current.settle(); });

      // The refresh is in flight right now. The canvas must still be mounted.
      expect(result.current.isLoading).toBe(false);

      await act(async () => { release(); await pending; });
    });

    it("still fetches the tree again", async () => {
      setupInvoke();
      const { result } = await loadedHook();
      const before = vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "load_mindmap").length;

      await act(async () => { await result.current.settle(); });

      const after = vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "load_mindmap").length;
      expect(after).toBe(before + 1);
    });
  });

  describe("createNode", () => {
    it("domain child kind: calls create_domain with the correct subtype and parent_id", async () => {
      const newDomain = mkDomain({ id: storedRowId(10), subtype: "project", title: "Ops", parent_id: storedRowId(1) });
      setupInvoke({ create_domain: newDomain });
      const { result } = await loadedHook();

      let returned: { id: string; kind: string } | undefined;
      await act(async () => {
        returned = await result.current.createNode(`domain-${storedRowId(1)}`, "aspect", "project", "Ops");
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("create_domain", {
        request: { title: "Ops", description: null, subtype: "project", parent_id: storedRowId(1), status: null, knowledge_base_directory: null },
      });
      // The placeholder comes back at once; the server's id replaces it when the create is answered.
      expect(returned?.id).toMatch(/^tmp:/);
      expect(returned?.kind).toBe("project");
      await act(async () => { await usePendingWritesStore.getState().whenDrained(); });
      expect(usePendingWritesStore.getState().aliases.get(returned?.id ?? "")).toBe(`domain-${storedRowId(10)}`);
    });

    it("goal child kind: calls create_goal with kindToParentType of the parent", async () => {
      const newGoal = mkGoal({ id: storedRowId(20), title: "New Goal" });
      setupInvoke({ create_goal: newGoal });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.createNode(`domain-${storedRowId(1)}`, "aspect", "goal", "New Goal");
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("create_goal", {
        request: { title: "New Goal", parent_type: "project", parent_id: storedRowId(1) },
      });
    });

    it("task child kind: calls create_task with the parent_type", async () => {
      const newTask = mkTask({ id: storedRowId(30), title: "New Task" });
      setupInvoke({ create_task: newTask });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.createNode(`goal-${storedRowId(1)}`, "goal", "task", "New Task");
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("create_task", {
        request: { title: "New Task", parent_type: "goal", parent_id: storedRowId(1) },
      });
    });

    it("info child kind: calls create_info with the parent_type and next position", async () => {
      const newInfo = { id: storedRowId(40), body: "My note", parent_type: "goal", parent_id: storedRowId(1), position: 0 };
      setupInvoke({ create_info: newInfo });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.createNode(`goal-${storedRowId(1)}`, "goal", "info", "My note");
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("create_info", {
        request: expect.objectContaining({ body: "My note", parent_type: "goal", parent_id: storedRowId(1) }),
      });
    });

    it("a habit occurrence takes its child like any parent, by its own row id", async () => {
      // The same gesture as anywhere else — Tab on the selected node — and the same command: the
      // occurrence is a row with a UUID id, and the backend hangs the child on that iteration.
      const occurrence = mkTask({
        id: "6f1c2d4e-0000-5000-8000-000000000003", title: "Groceries", parent_type: "goal", parent_id: storedRowId(1),
        origin: occurrenceOrigin({ habitId: 3, itemType: "flow_root", itemId: 3 }),
      });
      const envelope = mindmapEnvelope({ domains: [ASPECT], goals: [GOAL], tasks: [occurrence] });
      vi.mocked(invoke).mockImplementation((cmd: string) => {
        if (cmd === "load_mindmap") return Promise.resolve(currentBoard(envelope));
        if (cmd === "create_task") return Promise.resolve(mkTask({ id: storedRowId(42), title: "buy milk" }));
        return Promise.resolve(null);
      });
      const { result } = await loadedHook();

      let returned: { id: string; kind: string } | undefined;
      await act(async () => {
        returned = await result.current.createNode(`task-${String(occurrence.id)}`, "task", "task", "buy milk");
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("create_task", {
        request: expect.objectContaining({ title: "buy milk", parent_type: "task", parent_id: occurrence.id }),
      });
      await act(async () => { await usePendingWritesStore.getState().whenDrained(); });
      expect(usePendingWritesStore.getState().aliases.get(returned?.id ?? "")).toBe(`task-${storedRowId(42)}`);
    });

    it("throws for an invalid child kind", async () => {
      const { result } = await loadedHook();

      await expect(
        act(async () => {
          await result.current.createNode(`domain-${storedRowId(1)}`, "aspect", "aspect" as "domain", "X");
        }),
      ).rejects.toThrow('Cannot create a node of kind "aspect"');
    });
  });

  describe("renameNode", () => {
    it("goal: calls update_goal with the new title", async () => {
      setupInvoke({ update_goal: { ...GOAL, title: "Renamed" } });
      const { result } = await loadedHook();

      await act(async () => { await result.current.renameNode(`goal-${storedRowId(1)}`, "goal", "Renamed"); });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("update_goal", { id: storedRowId(1), request: { title: "Renamed" } });
    });

    it("task: calls update_task with the new title", async () => {
      setupInvoke({ update_task: { ...TASK, title: "Renamed" } });
      const { result } = await loadedHook();

      await act(async () => { await result.current.renameNode(`task-${storedRowId(1)}`, "task", "Renamed"); });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("update_task", { id: storedRowId(1), request: { title: "Renamed" } });
    });

    it("info: calls update_info with body as title", async () => {
      const INFO = mkInfo({ id: storedRowId(5), parent_type: "goal", parent_id: storedRowId(1) });
      setupInvoke({ list_infos: [INFO], update_info: { ...INFO, body: "Updated" } });
      const { result } = await loadedHook();

      await act(async () => { await result.current.renameNode(`info-${storedRowId(5)}`, "info", "Updated"); });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("update_info", { id: storedRowId(5), request: { body: "Updated" } });
    });

    it("domain/aspect/project: calls update_domain with the new title", async () => {
      setupInvoke({ update_domain: { ...ASPECT, title: "Renamed" } });
      const { result } = await loadedHook();

      await act(async () => { await result.current.renameNode(`domain-${storedRowId(1)}`, "aspect", "Renamed"); });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("update_domain", { id: storedRowId(1), request: { title: "Renamed" } });
    });
  });

  describe("renameNode through the lane", () => {
    it("shows the new title at once, with the cue, and settles on the answer", async () => {
      let answer: (row: unknown) => void = () => undefined;
      setupInvoke({ update_task: new Promise((resolve) => { answer = resolve; }) });
      const { result } = await loadedHook();
      usePendingWritesStore.getState().reset();

      await act(async () => { await result.current.renameNode(`task-${storedRowId(1)}`, "task", "Renamed"); });
      const shown = result.current.tree.children[0]?.children[0]?.children.find((n) => n.id === `task-${storedRowId(1)}`);
      expect(shown).toMatchObject({ title: "Renamed", pending: true });

      await act(async () => { answer({ ...TASK, title: "Renamed" }); });
      await waitFor(() => expect(usePendingWritesStore.getState().writes[0]?.state).not.toBe("sending"));
    });

    it("puts the old title back with one toast when the rename is refused", async () => {
      const rejected = Promise.reject(new Error("title is taken"));
      rejected.catch(() => undefined);
      setupInvoke({ update_task: rejected });
      const { result } = await loadedHook();
      usePendingWritesStore.getState().reset();
      useMindmapStore.getState().clearToast();

      await act(async () => { await result.current.renameNode(`task-${storedRowId(1)}`, "task", "Renamed"); });
      await waitFor(() => expect(usePendingWritesStore.getState().writes).toHaveLength(0));

      const task = result.current.tree.children[0]?.children[0]?.children.find((n) => n.id === `task-${storedRowId(1)}`);
      expect(task?.title).toBe(TASK.title);
      expect(useMindmapStore.getState().pendingToast).toMatchObject({
        nodeId: `task-${storedRowId(1)}`, message: "warnings:renameFailed",
      });
    });
  });

  describe("moveNode", () => {
    it("goal: calls update_goal with the new parent and position", async () => {
      setupInvoke({ update_goal: GOAL });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.moveNode(`goal-${storedRowId(1)}`, "goal", `domain-${storedRowId(1)}`, "aspect", 3);
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("update_goal", {
        id: storedRowId(1), request: { parent_type: "project", parent_id: storedRowId(1), position: 3 },
      });
    });

    it("task: calls update_task with the new parent and position", async () => {
      setupInvoke({ update_task: TASK });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.moveNode(`task-${storedRowId(1)}`, "task", `goal-${storedRowId(1)}`, "goal", 0);
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("update_task", {
        id: storedRowId(1), request: { parent_type: "goal", parent_id: storedRowId(1), position: 0 },
      });
    });

    it("info: calls update_info with the new parent and position", async () => {
      const INFO = mkInfo({ id: storedRowId(5), parent_type: "goal", parent_id: storedRowId(1) });
      setupInvoke({ list_infos: [INFO], update_info: INFO });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.moveNode(`info-${storedRowId(5)}`, "info", `task-${storedRowId(1)}`, "task", 1);
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("update_info", {
        id: storedRowId(5), request: { parent_type: "task", parent_id: storedRowId(1), position: 1 },
      });
    });

    // Regression: a flow had no branch of its own, so its database id was handed to
    // `update_domain` — reparenting whichever domain happened to share that id (here the
    // aspect, which is also id 1) while the flow itself never moved.
    it("flow: calls update_flow with the new parent and never touches a domain", async () => {
      const FLOW = mkFlow({ id: storedRowId(1), parent_type: "domain", parent_id: storedRowId(1) });
      setupInvoke({ list_flows: [FLOW], update_flow: FLOW });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.moveNode(`flow-${storedRowId(1)}`, "flow", `domain-${storedRowId(1)}`, "aspect", 2);
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("update_flow", {
        id: storedRowId(1), request: { parent_type: "aspect", parent_id: storedRowId(1), position: 2 },
      });
      expect(vi.mocked(invoke)).not.toHaveBeenCalledWith("update_domain", expect.anything());
    });

    it("flow: records a goal parent as parent_type \"goal\"", async () => {
      const FLOW = mkFlow({ id: storedRowId(1), parent_type: "domain", parent_id: storedRowId(1) });
      setupInvoke({ list_flows: [FLOW], update_flow: FLOW });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.moveNode(`flow-${storedRowId(1)}`, "flow", `goal-${storedRowId(1)}`, "goal", 0);
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("update_flow", {
        id: storedRowId(1), request: { parent_type: "goal", parent_id: storedRowId(1), position: 0 },
      });
    });

    // Instances render under the Target Node, and a null target *means* "my parent", resolved when
    // the iterations are placed. So a move rewrites the parent and nothing else: the instances come
    // along by construction, with no inference in the move path.
    it("flow: writes no Target Node for a flow whose target is the derived parent", async () => {
      const FLOW = mkFlow({ id: storedRowId(1), parent_type: "domain", parent_id: storedRowId(1), target_type: null, target_id: null });
      setupInvoke({ list_flows: [FLOW], update_flow: FLOW });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.moveNode(`flow-${storedRowId(1)}`, "flow", `goal-${storedRowId(1)}`, "goal", 0);
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("update_flow", {
        id: storedRowId(1), request: { parent_type: "goal", parent_id: storedRowId(1), position: 0 },
      });
    });

    it("flow: leaves a Target Node pointed somewhere other than its parent alone", async () => {
      const FLOW = mkFlow({ id: storedRowId(1), parent_type: "domain", parent_id: storedRowId(1), target_type: "goal", target_id: storedRowId(1) });
      setupInvoke({ list_flows: [FLOW], update_flow: FLOW });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.moveNode(`flow-${storedRowId(1)}`, "flow", `goal-${storedRowId(1)}`, "goal", 0);
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("update_flow", {
        id: storedRowId(1), request: { parent_type: "goal", parent_id: storedRowId(1), position: 0 },
      });
    });

    it("flow: refuses a parent a flow may not hang from", async () => {
      const FLOW = mkFlow({ id: storedRowId(1), parent_type: "domain", parent_id: storedRowId(1) });
      setupInvoke({ list_flows: [FLOW] });
      const { result } = await loadedHook();

      await expect(
        act(async () => {
          await result.current.moveNode(`flow-${storedRowId(1)}`, "flow", `task-${storedRowId(1)}`, "task", 0);
        }),
      ).rejects.toThrow('Flows cannot hang from a node of kind "task"');
      expect(vi.mocked(invoke)).not.toHaveBeenCalledWith("update_flow", expect.anything());
    });

    it("flow_goal: calls update_flow_goal with its in-flow parent", async () => {
      const FLOW = mkFlow({ id: storedRowId(5) });
      const FLOW_GOAL: FlowGoal = { id: storedRowId(3), flow_id: storedRowId(5), title: "Milestone", parent_type: "flow", parent_id: storedRowId(5), position: 0, is_private: false };
      setupInvoke({ list_flows: [FLOW], list_all_flow_goals: [FLOW_GOAL], update_flow_goal: FLOW_GOAL });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.moveNode(`flowgoal-${storedRowId(3)}`, "flow_goal", `flow-${storedRowId(5)}`, "flow", 1);
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("update_flow_goal", {
        id: storedRowId(3), request: { parent_type: "flow", parent_id: storedRowId(5), position: 1 },
      });
    });

    it("flow_task: calls update_flow_task with its in-flow parent", async () => {
      const FLOW = mkFlow({ id: storedRowId(5) });
      const FLOW_GOAL: FlowGoal = { id: storedRowId(3), flow_id: storedRowId(5), title: "Milestone", parent_type: "flow", parent_id: storedRowId(5), position: 0, is_private: false };
      const FLOW_TASK: FlowTask = { id: storedRowId(4), flow_id: storedRowId(5), title: "Step", parent_type: "flow", parent_id: storedRowId(5), position: 1, is_private: false };
      setupInvoke({
        list_flows: [FLOW], list_all_flow_goals: [FLOW_GOAL], list_all_flow_tasks: [FLOW_TASK],
        update_flow_task: FLOW_TASK,
      });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.moveNode(`flowtask-${storedRowId(4)}`, "flow_task", `flowgoal-${storedRowId(3)}`, "flow_goal", 0);
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("update_flow_task", {
        id: storedRowId(4), request: { parent_type: "flow_goal", parent_id: storedRowId(3), position: 0 },
      });
    });

    it("tag: calls update_domain with the new parent and position", async () => {
      const TAG = mkDomain({ id: storedRowId(7), subtype: "tag", parent_id: storedRowId(1), title: "urgent" });
      setupInvoke({ list_domains: [ASPECT, TAG], update_domain: TAG });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.moveNode(`domain-${storedRowId(7)}`, "tag", `domain-${storedRowId(1)}`, "aspect", 4);
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("update_domain", {
        id: storedRowId(7), request: { parent_id: storedRowId(1), position: 4 },
      });
    });

    it("aspect: refuses the move rather than silently giving the aspect a parent", async () => {
      const { result } = await loadedHook();

      await expect(
        act(async () => {
          await result.current.moveNode(`domain-${storedRowId(1)}`, "aspect", `domain-${storedRowId(1)}`, "aspect", 0);
        }),
      ).rejects.toThrow("Aspects are top level and cannot be moved");
      expect(vi.mocked(invoke)).not.toHaveBeenCalledWith("update_domain", expect.anything());
    });
  });

  describe("duplicateNode", () => {
    /** Flow 1 under the aspect, holding goal item 3 with task item 4 beneath it. */
    const FLOW_TEMPLATE = {
      list_flows: [mkFlow()],
      list_all_flow_goals: [
        { id: storedRowId(3), flow_id: storedRowId(1), title: "Milestone", parent_type: "flow", parent_id: storedRowId(1), position: 0, is_private: false },
      ],
      list_all_flow_tasks: [
        { id: storedRowId(4), flow_id: storedRowId(1), title: "Step", parent_type: "flow_goal", parent_id: storedRowId(3), position: 0, is_private: false },
      ],
    };

    it("goal: calls duplicate_goal with the target and position", async () => {
      setupInvoke({ duplicate_goal: { copy: GOAL, left_behind: [] } });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.duplicateNode(`goal-${storedRowId(1)}`, "goal", `domain-${storedRowId(1)}`, "aspect", 3);
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("duplicate_goal", {
        id: storedRowId(1), targetType: "project", targetId: storedRowId(1), position: 3,
      });
    });

    it("task: calls duplicate_task with the target and position", async () => {
      setupInvoke({ duplicate_task: { copy: TASK, left_behind: [] } });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.duplicateNode(`task-${storedRowId(1)}`, "task", `goal-${storedRowId(1)}`, "goal", 0);
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("duplicate_task", {
        id: storedRowId(1), targetType: "goal", targetId: storedRowId(1), position: 0,
      });
    });

    // The copy reports the rows hung on Habit occurrences it could not carry; the paste names them.
    it("hands back what the copy left behind on Habit occurrences", async () => {
      const leftBehind = [{ child_type: "task", child_id: storedRowId(9), title: "buy milk" }];
      setupInvoke({ duplicate_task: { copy: TASK, left_behind: leftBehind } });
      const { result } = await loadedHook();

      let reported: unknown;
      await act(async () => {
        reported = await result.current.duplicateNode(`task-${storedRowId(1)}`, "task", `goal-${storedRowId(1)}`, "goal", 0);
      });

      expect(reported).toEqual(leftBehind);
    });

    it("info: calls duplicate_info with the target's own kind as parent type", async () => {
      const INFO = mkInfo({ id: storedRowId(5), parent_type: "goal", parent_id: storedRowId(1) });
      setupInvoke({ list_infos: [INFO], duplicate_info: { copy: INFO, left_behind: [] } });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.duplicateNode(`info-${storedRowId(5)}`, "info", `task-${storedRowId(1)}`, "task", 1);
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("duplicate_info", {
        id: storedRowId(5), targetType: "task", targetId: storedRowId(1), position: 1,
      });
    });

    it("project: calls duplicate_domain, which takes a target id and no target type", async () => {
      const PROJECT = mkDomain({ id: storedRowId(5), subtype: "project", parent_id: storedRowId(1), title: "Ops" });
      setupInvoke({ list_domains: [ASPECT, PROJECT], duplicate_domain: { copy: PROJECT, left_behind: [] } });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.duplicateNode(`domain-${storedRowId(5)}`, "project", `domain-${storedRowId(1)}`, "aspect", 2);
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("duplicate_domain", {
        id: storedRowId(5), targetId: storedRowId(1), position: 2,
      });
    });

    it("refuses an aspect rather than writing a second one", async () => {
      setupInvoke({});
      const { result } = await loadedHook();

      await expect(
        act(async () => {
          await result.current.duplicateNode(`domain-${storedRowId(1)}`, "aspect", `domain-${storedRowId(1)}`, "aspect", 0);
        }),
      ).rejects.toThrow("Aspects are fixed and cannot be duplicated");
      expect(vi.mocked(invoke)).not.toHaveBeenCalledWith("duplicate_domain", expect.anything());
    });

    it("flow: calls duplicate_flow with the parent the paste chose", async () => {
      setupInvoke({ list_flows: [mkFlow()], duplicate_flow: mkFlow({ id: storedRowId(2) }) });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.duplicateNode(`flow-${storedRowId(1)}`, "flow", `domain-${storedRowId(1)}`, "aspect", 2);
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("duplicate_flow", {
        flowId: storedRowId(1), parentType: "aspect", parentId: storedRowId(1), position: 2,
      });
    });

    it("flow item: calls duplicate_flow_item with its in-flow parent", async () => {
      setupInvoke({ ...FLOW_TEMPLATE, duplicate_flow_item: 9 });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.duplicateNode(`flowtask-${storedRowId(4)}`, "flow_task", `flowgoal-${storedRowId(3)}`, "flow_goal", 1);
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("duplicate_flow_item", {
        itemType: "flow_task", itemId: storedRowId(4), parentType: "flow_goal", parentId: storedRowId(3), position: 1,
      });
    });

    it("refuses a flow pasted onto a node no Flow can hang from", async () => {
      setupInvoke({ list_flows: [mkFlow()] });
      const { result } = await loadedHook();

      await expect(
        act(async () => {
          await result.current.duplicateNode(`flow-${storedRowId(1)}`, "flow", `task-${storedRowId(1)}`, "task", 0);
        }),
      ).rejects.toThrow('Flows cannot hang from a node of kind "task"');
      expect(vi.mocked(invoke)).not.toHaveBeenCalledWith("duplicate_flow", expect.anything());
    });

    it("refuses a flow item pasted onto a real node", async () => {
      setupInvoke(FLOW_TEMPLATE);
      const { result } = await loadedHook();

      await expect(
        act(async () => {
          await result.current.duplicateNode(`flowtask-${storedRowId(4)}`, "flow_task", `goal-${storedRowId(1)}`, "goal", 0);
        }),
      ).rejects.toThrow('Flow items cannot hang from a node of kind "goal"');
      expect(vi.mocked(invoke)).not.toHaveBeenCalledWith("duplicate_flow_item", expect.anything());
    });
  });

  describe("pasteNodes", () => {
    it("copies every node in one paste gesture, each a position further on", async () => {
      setupInvoke({ run_gesture: [{ id: storedRowId(9), left_behind: [] }, { id: storedRowId(10), left_behind: [] }] });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.pasteNodes(
          [{ id: `task-${storedRowId(1)}`, kind: "task" }, { id: `goal-${storedRowId(1)}`, kind: "goal" }], `goal-${storedRowId(1)}`, "goal", 3, true,
        );
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("run_gesture", {
        name: "paste",
        steps: [
          { op: "duplicate", kind: "task", id: storedRowId(1), parent_kind: "goal", parent_id: storedRowId(1), position: 3 },
          { op: "duplicate", kind: "goal", id: storedRowId(1), parent_kind: "goal", parent_id: storedRowId(1), position: 4 },
        ],
      });
    });

    it("moves on a cut", async () => {
      setupInvoke({ run_gesture: [{ id: storedRowId(1) }] });
      const { result } = await loadedHook();

      await act(async () => { await result.current.pasteNodes([{ id: `task-${storedRowId(1)}`, kind: "task" }], `goal-${storedRowId(1)}`, "goal", 0, false); });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("run_gesture", {
        name: "paste",
        steps: [{ op: "move", kind: "task", id: storedRowId(1), parent_kind: "goal", parent: storedRowId(1), position: 0 }],
      });
    });
  });

  describe("insertParent", () => {
    it("makes the parent and moves the node under it in one gesture, answering the new node", async () => {
      setupInvoke({ run_gesture: [{ id: storedRowId(42) }, { id: storedRowId(1) }] });
      const { result } = await loadedHook();

      let made = "";
      await act(async () => { made = await result.current.insertParent(`task-${storedRowId(1)}`, "task", `goal-${storedRowId(1)}`, "goal"); });

      expect(made).toBe(`goal-${storedRowId(42)}`);
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("run_gesture", {
        name: "insert-parent",
        steps: [
          { op: "create_goal", request: { title: "", parent_type: "goal", parent_id: storedRowId(1) } },
          { op: "move", kind: "task", id: storedRowId(1), parent_kind: "goal", parent: { step: 0 }, position: 0 },
        ],
      });
    });
  });

  describe("removeNode", () => {
    it("goal: deletes it by its db id, as one gesture operation", async () => {
      setupInvoke({ delete_nodes: undefined });
      const { result } = await loadedHook();

      await act(async () => { await result.current.removeNode([{ id: `goal-${storedRowId(1)}`, kind: "goal" }]); });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("delete_nodes", { nodes: [{ kind: "goal", id: storedRowId(1) }] });
    });

    it("task: deletes it by its db id, as one gesture operation", async () => {
      setupInvoke({ delete_nodes: undefined });
      const { result } = await loadedHook();

      await act(async () => { await result.current.removeNode([{ id: `task-${storedRowId(1)}`, kind: "task" }]); });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("delete_nodes", { nodes: [{ kind: "task", id: storedRowId(1) }] });
    });

    it("domain/project: deletes it by its db id, as one gesture operation", async () => {
      setupInvoke({ delete_nodes: undefined });
      const { result } = await loadedHook();

      // Wire a project under the aspect so it can be deleted
      const PROJECT = mkDomain({ id: storedRowId(5), subtype: "project", parent_id: storedRowId(1), title: "Ops" });
      setupInvoke({ list_domains: [ASPECT, PROJECT], delete_nodes: undefined });
      await act(async () => { await result.current.settle(); });
      await waitFor(() => expect(result.current.isLoading).toBe(false));

      await act(async () => { await result.current.removeNode([{ id: `domain-${storedRowId(5)}`, kind: "project" }]); });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("delete_nodes", { nodes: [{ kind: "project", id: storedRowId(5) }] });
    });

    it("aspect: skips deletion (aspects are immutable)", async () => {
      const { result } = await loadedHook();

      await act(async () => { await result.current.removeNode([{ id: `domain-${storedRowId(1)}`, kind: "aspect" }]); });

      expect(vi.mocked(invoke)).not.toHaveBeenCalledWith("delete_nodes", expect.anything());
    });
  });

  describe("reorderNode", () => {
    it("swaps positions of a task with the next sibling", async () => {
      setupInvoke({ update_task: TASK });
      const { result } = await loadedHook();

      await act(async () => { await result.current.reorderNode(`task-${storedRowId(1)}`, 1); });

      // task-1 gets task-2's position (1), task-2 gets task-1's position (0)
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("update_task", { id: storedRowId(1), request: { position: 1 } });
      expect(vi.mocked(invoke)).toHaveBeenCalledWith("update_task", { id: storedRowId(2), request: { position: 0 } });
    });

    it("does nothing when the node has no next sibling in the given direction", async () => {
      const { result } = await loadedHook();
      const callCountAfterLoad = vi.mocked(invoke).mock.calls.length;

      await act(async () => { await result.current.reorderNode(`task-${storedRowId(2)}`, 1); });

      expect(vi.mocked(invoke).mock.calls.length).toBe(callCountAfterLoad);
    });
  });

  describe("reorderNode beside a Habit's occurrence", () => {
    const occurrence = (id: number, position: number): Task => mkTask({
      id: storedRowId(id), parent_type: "goal", parent_id: storedRowId(1), title: "Stretch", position,
      origin: occurrenceOrigin({ index: position }),
    });

    async function reorder(tasks: Task[], id: number, direction: 1 | -1): Promise<unknown[]> {
      setupInvoke({ list_tasks: tasks, update_task: TASK });
      const { result } = await loadedHook();
      await act(async () => { await result.current.reorderNode(`task-${storedRowId(id)}`, direction); });
      return vi.mocked(invoke).mock.calls.filter(([command]) => command === "update_task").map(([, args]) => args);
    }

    it("moves past the occurrences to the next ordinary sibling, writing nothing on them", async () => {
      const below = { ...TASK2, position: 3 };

      const written = await reorder([TASK, occurrence(8, 1), occurrence(9, 2), below], 1, 1);

      expect(written).toEqual([
        { id: storedRowId(1), request: { position: 3 } },
        { id: storedRowId(2), request: { position: 0 } },
      ]);
    });

    it("does nothing when only occurrences lie that way", async () => {
      const written = await reorder([occurrence(8, 0), { ...TASK, position: 5 }], 1, -1);

      expect(written).toEqual([]);
    });
  });

  describe("createChild", () => {
    it("creates a goal child when parent is a goal", async () => {
      const newGoal = mkGoal({ id: storedRowId(50), title: "" });
      setupInvoke({ create_goal: newGoal });
      const { result } = await loadedHook();

      await act(async () => { await result.current.createChild(`goal-${storedRowId(1)}`, "goal", "Sub-goal"); });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("create_goal", {
        request: { title: "Sub-goal", parent_type: "goal", parent_id: storedRowId(1) },
      });
    });

    it("creates a task child when parent is a task", async () => {
      const newTask = mkTask({ id: storedRowId(50), title: "" });
      setupInvoke({ create_task: newTask });
      // Wire a task under the goal so createChild has a task node to act on
      const { result } = renderHook(() => useMindmapData());
      await waitFor(() => expect(result.current.isLoading).toBe(false));

      await act(async () => { await result.current.createChild(`task-${storedRowId(1)}`, "task", "Sub-task"); });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("create_task", {
        request: { title: "Sub-task", parent_type: "task", parent_id: storedRowId(1) },
      });
    });
  });

  describe("moveNode — domain variant", () => {
    it("domain/project kind: calls update_domain via dynamic import with parent_id and position", async () => {
      const PROJECT = mkDomain({ id: storedRowId(5), subtype: "project", parent_id: storedRowId(1), title: "Ops" });
      setupInvoke({ list_domains: [ASPECT, PROJECT], update_domain: PROJECT });
      const { result } = await loadedHook();

      await act(async () => {
        await result.current.moveNode(`domain-${storedRowId(5)}`, "project", `domain-${storedRowId(1)}`, "aspect", 2);
      });

      expect(vi.mocked(invoke)).toHaveBeenCalledWith("update_domain", {
        id: storedRowId(5), request: { parent_id: storedRowId(1), position: 2 },
      });
    });
  });
});

describe("decorateIterationRoots", () => {
  function mkHabit(overrides: Partial<Flow> = {}): Flow {
    return {
      id: storedRowId(3), title: "Exercise", instance_type: "task",
      parent_type: "domain", parent_id: storedRowId(1),
      target_type: "goal", target_id: storedRowId(5),
      flow_duration_n: 1, flow_duration_kind: "week",
      flow_window_part: null, flow_window_time_start: null, flow_window_time_end: null,
      is_habit: true, archived_on: null, root_plan_kind: null, root_plan_start: null, root_plan_end: null,
      verdict_window_n: null, verdict_window_kind: null, position: 0, is_private: false, ...overrides,
    };
  }

  /** An iteration root as the board builds it from its row: a node carrying the row's `origin`. */
  function rootNode(kind: "task" | "goal" | "commitment", extra: Partial<MindmapNode> = {}): MindmapNode {
    return {
      id: `${kind}-root`, kind, title: "Exercise", position: 0, tagIds: [], children: [],
      ...occurrenceRow({
        habitId: 3, itemType: "flow_root", itemId: 3, index: 2,
        startDate: "2026-01-05", windowEnd: "2026-01-12T00:00:00",
      }),
      ...extra,
    };
  }

  const LABELS = useScopeLabels();
  const CARRIES = ({ title, scope, first }: { title: string; scope: string; first: string }): string =>
    `${title} ${scope} from ${first}`;

  it("draws a root carrying missed windows as `{title} {scope} from {first}`", () => {
    const root = rootNode("task");
    const habit = root.origin?.kind === "habit" ? root.origin : undefined;
    if (habit === undefined) throw new Error("an iteration root carries a habit origin");
    habit.iteration_scope.missed_from = "2025-12-22";
    decorateIterationRoots(root, [mkHabit()], LABELS, "2026-01-06T09:00:00", CARRIES);
    expect(root.title).toBe("Exercise W2 from W52");
    expect(root.rowTitle).toBe("Exercise");
  });

  it("draws the root as `{title} {start scope}` and keeps the row's own title for the editor", () => {
    const root = rootNode("task");
    decorateIterationRoots(root, [mkHabit()], LABELS, "2026-01-06T09:00:00", CARRIES);
    expect(root.title).toBe("Exercise W2");
    expect(root.rowTitle).toBe("Exercise");
  });

  it("reads where the window sits, whether it has passed and how it ended off the origin", () => {
    const open = rootNode("task", { status: "todo" });
    const done = rootNode("task", { id: "task-done", status: "done" });
    decorateIterationRoots(open, [mkHabit()], LABELS, "2026-01-06T09:00:00", CARRIES);
    decorateIterationRoots(done, [mkHabit()], LABELS, "2026-02-01T09:00:00", CARRIES);
    expect(open.habitIteration).toEqual({
      flowId: storedRowId(3), flowTitle: "Exercise", index: 2, scopeKind: "week",
      anchorDate: "2026-01-05", windowEnd: "2026-01-12T00:00:00", passed: false, done: false,
    });
    expect(done.habitIteration?.passed).toBe(true);
    expect(done.habitIteration?.done).toBe(true);
  });

  it("marks an owed iteration so the fold leaves it in view", () => {
    const owed = rootNode("task", { status: "todo" });
    const habit = owed.origin?.kind === "habit" ? owed.origin : undefined;
    if (habit === undefined) throw new Error("an iteration root carries a habit origin");
    habit.iteration_scope.owed = true;
    const plain = rootNode("task", { id: "task-plain", status: "todo" });
    decorateIterationRoots(owed, [mkHabit()], LABELS, "2026-02-01T09:00:00", CARRIES);
    decorateIterationRoots(plain, [mkHabit()], LABELS, "2026-02-01T09:00:00", CARRIES);
    expect(owed.habitIteration?.owed).toBe(true);
    expect(plain.habitIteration?.owed).toBeUndefined();
  });

  it("counts a goal root done once achieved, and a commitment root only once kept", () => {
    const goal = rootNode("goal", { status: "achieved" });
    const broken = rootNode("commitment", { verdict: "broken" });
    const kept = rootNode("commitment", { id: "commitment-kept", verdict: "kept" });
    for (const node of [goal, broken, kept]) {
      decorateIterationRoots(node, [mkHabit()], LABELS, "2026-02-01T09:00:00", CARRIES);
    }
    expect(goal.habitIteration?.done).toBe(true);
    expect(broken.habitIteration?.done).toBe(false);
    expect(kept.habitIteration?.done).toBe(true);
  });

  it("falls back to the raw start date for a sub-day window, which has no scope label", () => {
    const root = rootNode("task");
    decorateIterationRoots(root, [mkHabit({ flow_duration_kind: "exact" })], LABELS, "2026-01-06T09:00:00", CARRIES);
    expect(root.title).toBe("Exercise 2026-01-05");
    expect(root.habitIteration?.scopeKind).toBeNull();
  });

  it("leaves an occurrence below the root, and every stored row, as it is", () => {
    const item: MindmapNode = {
      id: "task-item", kind: "task", title: "Stretch", position: 0, tagIds: [], children: [],
      ...occurrenceRow({ habitId: 3, itemType: "flow_task", itemId: 4 }),
    };
    const stored: MindmapNode = { id: `task-${storedRowId(1)}`, rowId: storedRowId(1), kind: "task", title: "Plain", position: 0, tagIds: [], children: [] };
    const parent: MindmapNode = { id: "root", kind: "domain", title: "", position: 0, tagIds: [], children: [item, stored] };
    decorateIterationRoots(parent, [mkHabit()], LABELS, "2026-01-06T09:00:00", CARRIES);
    expect(item.title).toBe("Stretch");
    expect(item.habitIteration).toBeUndefined();
    expect(stored.title).toBe("Plain");
    expect(stored.rowTitle).toBeUndefined();
  });
});

describe("buildTree — a delegated Task's wait and its holder", () => {
  function delegationWait(taskId: string, title: string): Expectation {
    return {
      id: "6c2e8d4f-0000-5000-8000-0000000000aa", title, parent_type: "task", parent_id: taskId,
      status: "pending", archival: "live", time_scope: null, tag_ids: [], position: 0, is_private: false,
      origin: { kind: "delegation_wait", task_id: taskId },
    };
  }

  const label = (title: string, delegateName: string | null) => `${delegateName ?? "?"} finish: ${title}`;

  function build(task: Task, wait: Expectation, names: ReadonlyMap<string, string> = new Map()) {
    const root = buildTree(
      [mkDomain()], [mkGoal()], [task], [], [], [], [], [], [], [], [], [], [], [wait], label, undefined, undefined, undefined, undefined, undefined, names,
    );
    const taskNode = root.children[0]?.children[0]?.children[0];
    return { taskNode, waitNode: taskNode?.children.find((child) => child.kind === "expectation") };
  }

  it("names a Person by their name, and carries it on the Task for its badge", () => {
    const { waitNode, taskNode } = build(
      mkTask({ id: storedRowId(9), title: "Book the venue", delegate_to: { kind: "person", id: storedRowId(4) } }),
      delegationWait(storedRowId(9), "Book the venue"),
      new Map([[storedRowId(4), "Tuli"]]),
    );
    expect(waitNode?.title).toBe("Tuli finish: Book the venue");
    expect(waitNode?.rowTitle).toBe("Book the venue");
    expect(taskNode?.delegateName).toBe("Tuli");
  });

  it("calls a Person whose name is not known by the fallback", () => {
    const { waitNode } = build(
      mkTask({ id: storedRowId(9), title: "Book the venue", delegate_to: { kind: "person", id: storedRowId(4) } }),
      delegationWait(storedRowId(9), "Book the venue"),
    );
    expect(waitNode?.title).toBe("? finish: Book the venue");
  });

  it("draws a wait given a title of its own with that title", () => {
    const { waitNode } = build(
      mkTask({ id: storedRowId(9), title: "Book the venue", delegate_to: { kind: "person", id: storedRowId(4) } }),
      delegationWait(storedRowId(9), "Hear back about the venue"),
      new Map([[storedRowId(4), "Tuli"]]),
    );
    expect(waitNode?.title).toBe("Hear back about the venue");
  });
});
