import { describe, it, expect, vi, beforeEach } from "vitest";
import { occurrenceRow } from "@/test/occurrence";
import { renderHook, act } from "@testing-library/react";
import { useNodeActions } from "./use-node-actions";
import type { MindmapNode, NodeKind } from "@/utils/tree-layout";
import { CLIPBOARD_OP } from "@/stores/use-clipboard-store";

vi.mock("@/api/tasks", () => ({
  updateTask: vi.fn().mockResolvedValue({ id: "00000000-0000-7000-8000-000000000001", status: "in_progress" }),
  TASK_STATUS: { TODO: "todo", IN_PROGRESS: "in_progress", DONE: "done" },
  TASK_ARCHIVAL: { LIVE: "live", BACKLOG: "backlog" },
  // Read through `storedAgenticState`, which onCreateSibling uses to seed the new sibling.
  TASK_AGENTIC: { INHERIT: "inherit", YES: "yes", NO: "no" },
}));

// What a status press writes is the backend's (`tasks::rules::gestures`); these pin which node it
// is sent for, and what the hook says about the outcome.
vi.mock("@/api/node-gestures", () => ({
  stepTaskStatus: vi.fn().mockResolvedValue({ outcome: "written", backlog_cleared: null }),
}));

vi.mock("@/api/goals", () => ({
  updateGoal: vi.fn().mockResolvedValue({ id: "00000000-0000-7000-8000-000000000002", status: "achieved" }),
}));

vi.mock("@/api/flows", () => ({
  // The completion guard reads a rejection for the unfinished children it names; a resolved write
  // never reaches it, so every case here answers "not that refusal".
  unfinishedChildren: vi.fn(() => null),
}));

// The stub renders the key and every interpolation value it was given, so a test can pin *which*
// kinds a refusal named — not merely that some refusal fired. A count-only call still reads
// `key:count`, exactly as it did when count was the only thing a refusal had to say.
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, opts?: Record<string, unknown>) =>
      opts === undefined ? key : [key, ...Object.values(opts).map((value) => String(value))].join(":"),
  }),
}));

import { updateGoal } from "@/api/goals";
import { stepTaskStatus } from "@/api/node-gestures";
import { fixtureRowId } from "@/test/node-fixture";
import { ordinary } from "@/utils/status-mapping";
import { storedRowId } from "@/test/stored-id";

function mkNode(id: string, kind: NodeKind, children: MindmapNode[] = [], extra: Partial<MindmapNode> = {}): MindmapNode {
  // A stored Task always carries its typed status; the fixture derives it from the spelled one.
  const typed = kind === "task" && extra.status !== undefined && extra.taskStatus === undefined
    ? { taskStatus: ordinary(extra.status === "started" || extra.status === "in_progress" || extra.status === "done" ? extra.status : "todo") }
    : {};
  return { id, ...fixtureRowId(id), kind, title: id, position: 0, tagIds: [], children, ...typed, ...extra };
}

const TASK_NODE = mkNode("task-5", "task", [], { status: "todo" });
const TASK_DONE = mkNode("task-6", "task", [], { status: "done" });
const GOAL_NODE = mkNode("goal-2", "goal", [], { status: "active" });
const GOAL_ACHIEVED = mkNode("goal-8", "goal", [], { status: "achieved" });
const ASPECT = mkNode("aspect-1", "aspect");
const HABIT_ITER = mkNode("habit-3-0-virtual", "task", [], {
  status: "todo", ...occurrenceRow({ habitId: 3, itemType: "flow_root", itemId: 3, cycleId: 0 }),
});
const HABIT_DONE = mkNode("habit-3-1-virtual", "task", [], {
  status: "done", ...occurrenceRow({ habitId: 3, itemType: "flow_root", itemId: 3, cycleId: 0, index: 1 }),
});
const HABIT_ITEM = mkNode("habititem-flow_task-4-0-virtual", "task", [], {
  status: "todo", ...occurrenceRow({ habitId: 3, itemType: "flow_task", itemId: 4, cycleId: 0 }),
});
const HABIT_GOAL_DONE = mkNode("habititem-flow_goal-9-0-virtual", "goal", [], {
  status: "achieved", ...occurrenceRow({ habitId: 3, itemType: "flow_goal", itemId: 9, cycleId: 0 }),
});
const HABIT_TASK_IP = mkNode("habititem-flow_task-7-0-virtual", "task", [], {
  status: "in_progress", ...occurrenceRow({ habitId: 3, itemType: "flow_task", itemId: 7, cycleId: 0 }),
});
// A task that answered the Agentic question itself, and one that only reads as agentic because an
// ancestor does — the pair that tells "copy the stored column" apart from "copy what it resolves to".
const TASK_AGENTIC_YES = mkNode("task-10", "task", [], { status: "todo", agentic: true });
const TASK_AGENTIC_NO = mkNode("task-11", "task", [], { status: "todo", agentic: false });
const TASK_INHERITS_YES = mkNode("task-12", "task", [], { status: "todo", agentic: null, inheritedAgentic: true });
const COMMITMENT_NODE = mkNode("commitment-7", "commitment", [], { verdict: "kept" });
const FLOW_TASK_NODE = mkNode("flowtask-4", "flow_task");
const FLOW_NODE = mkNode("flow-1", "flow", [FLOW_TASK_NODE]);
const FLOW_NODE_2 = mkNode("flow-2", "flow", []);
// A folded run of passed Habit iterations: `habit_group` is a tally and a span drawn in place of
// many nodes, with no row of its own. Its kind is the one the drop rule used to fall through on.
const HABIT_RUN = mkNode("habitgroup-3-run", "habit_group", [], {
  virtual: true,
  habitGroup: {
    flowId: storedRowId(3), level: "run", passed: 3, done: 2, missed: 1,
    spanStart: "2026-09-14", spanEnd: "2026-09-16", spanLabel: "2026-09-14..2026-09-16",
  },
});
const PROJECT = mkNode("domain-3", "project", [TASK_NODE, TASK_DONE, GOAL_NODE, GOAL_ACHIEVED, ASPECT, HABIT_ITER, HABIT_DONE, HABIT_ITEM, HABIT_GOAL_DONE, HABIT_TASK_IP, TASK_AGENTIC_YES, TASK_AGENTIC_NO, TASK_INHERITS_YES, COMMITMENT_NODE, FLOW_NODE, FLOW_NODE_2]);
const ROOT = mkNode("root", "domain", [PROJECT]);

function makeOpts(overrides: Partial<Parameters<typeof useNodeActions>[0]> = {}) {
  return {
    tree: ROOT,
    clipboard: null,
    moveNode: vi.fn().mockResolvedValue(undefined),
    duplicateNode: vi.fn().mockResolvedValue([]),
    pasteNodes: vi.fn().mockResolvedValue([]),
    insertParent: vi.fn().mockResolvedValue("domain-99"),
    onRequestDelete: vi.fn(),
    settle: vi.fn().mockResolvedValue(undefined),
    renameNode: vi.fn().mockResolvedValue(undefined),
    createNode: vi.fn().mockResolvedValue(mkNode("domain-99", "domain")),
    createChild: vi.fn().mockResolvedValue(mkNode("domain-99", "domain")),
    selectNode: vi.fn(),
    setClipboard: vi.fn(),
    setEditingNodeId: vi.fn(),
    showToast: vi.fn(),
    onNewFlow: vi.fn(),
    onNewHabit: vi.fn(),
    onNewCommitment: vi.fn(),
    ...overrides,
  };
}

/**
 * What the stubbed `t` makes of a destination refusal: the frame, the count, the kind refused
 * (carrying its own count, which is what gives it a plural), the destination it was dropped on,
 * and the parents the drop rule does allow. Spelling it out here keeps the expectations readable
 * while still pinning every one of those parts.
 */
function refusedHere(child: NodeKind, parent: NodeKind, count: number, parents: readonly NodeKind[]): string {
  return [
    "pasteSkippedHere",
    String(count),
    `nodeKinds:${child}:${count}`,
    `nodeKinds:${parent}`,
    parents.map((kind) => `nodeKinds:${kind}`).join(", "),
  ].join(":");
}

/** A Task as a status write left it; the hook reads only the outcome around it. */
const WRITTEN = { id: storedRowId(5), title: "task-5", parent_type: "project", parent_id: storedRowId(3), status: { kind: "ordinary" as const, status: "in_progress" as const }, delegate_to: null, agentic: null, asynchronous: false, time_scope: null, on_scope_exit: null, plan: null, archival: "live" as const, tag_ids: [], position: 0, is_private: false };

describe("useNodeActions — onStatusClick", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(stepTaskStatus).mockResolvedValue({ outcome: "written", task: WRITTEN, backlog_cleared: null });
  });

  it("sends one step of the cycle for a task node", async () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onStatusClick("task-5"); });
    await vi.waitFor(() => expect(stepTaskStatus).toHaveBeenCalledWith(storedRowId(5), "advance"));
  });

  it("sends a done task's step for its own row", async () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onStatusClick("task-6"); });
    await vi.waitFor(() => expect(stepTaskStatus).toHaveBeenCalledWith(storedRowId(6), "advance"));
  });

  it("names the backlog the write cleared when a set-aside task is started", async () => {
    // Starting something you had put down takes it out of the backlog — one write, one undo step.
    // The toast comes from what the backend says the write did, never from predicting the rule here.
    vi.mocked(stepTaskStatus).mockResolvedValue({ outcome: "written", task: WRITTEN, backlog_cleared: "by_start" });
    const backlogged = mkNode("task-13", "task", [], { status: "todo", backlogged: true });
    const opts = makeOpts({ tree: mkNode("root", "domain", [mkNode("domain-3", "project", [backlogged])]) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onStatusClick("task-13"); });
    await vi.waitFor(() => expect(stepTaskStatus).toHaveBeenCalledWith(storedRowId(13), "advance"));
    await vi.waitFor(() => expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "task-13", message: "warnings:backlogClearedByStart",
    }));
  });

  it("says nothing about the backlog when the task was never in it", async () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onStatusClick("task-5"); });
    await vi.waitFor(() => expect(stepTaskStatus).toHaveBeenCalledWith(storedRowId(5), "advance"));
    expect(opts.showToast).not.toHaveBeenCalled();
  });

  it("sends no task step for a non-task node", () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onStatusClick("goal-2"); });
    expect(stepTaskStatus).not.toHaveBeenCalled();
  });

  it("toggles a real active goal to achieved on status click", async () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onStatusClick("goal-2"); });
    await vi.waitFor(() => expect(updateGoal).toHaveBeenCalledWith(storedRowId(2), { status: "achieved" }));
    expect(stepTaskStatus).not.toHaveBeenCalled();
  });

  it("toggles a real achieved goal back to active on status click", async () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onStatusClick("goal-8"); });
    await vi.waitFor(() => expect(updateGoal).toHaveBeenCalledWith(storedRowId(8), { status: "active" }));
  });

  it("sends an iteration root's step for its own row", async () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onStatusClick("habit-3-0-virtual"); });
    await vi.waitFor(() =>
      expect(stepTaskStatus).toHaveBeenCalledWith(HABIT_ITER.rowId, "advance"),
    );
  });

  it("sends a done iteration root's step for its own row", async () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onStatusClick("habit-3-1-virtual"); });
    await vi.waitFor(() => expect(stepTaskStatus).toHaveBeenCalledWith(HABIT_DONE.rowId, "advance"));
  });

  it("sends an occurrence's step for its own row", async () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onStatusClick("habititem-flow_task-7-0-virtual"); });
    await vi.waitFor(() => expect(stepTaskStatus).toHaveBeenCalledWith(HABIT_TASK_IP.rowId, "advance"));
  });

  it("un-achieves an achieved goal occurrence like any goal", async () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onStatusClick("habititem-flow_goal-9-0-virtual"); });
    await vi.waitFor(() => expect(updateGoal).toHaveBeenCalledWith(HABIT_GOAL_DONE.rowId, { status: "active" }));
  });

  it("advances one occurrence without touching the rest of the iteration", async () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onStatusClick("habititem-flow_task-4-0-virtual"); });
    await vi.waitFor(() => expect(stepTaskStatus).toHaveBeenCalledWith(HABIT_ITEM.rowId, "advance"));
    expect(stepTaskStatus).toHaveBeenCalledTimes(1);
  });
});

describe("useNodeActions — onStatusClick failures", () => {
  it("says so when the backend refuses a task's status cycle", async () => {
    const consoleError = vi.spyOn(console, "error").mockImplementation(() => undefined);
    vi.mocked(stepTaskStatus).mockRejectedValueOnce(new Error("database is locked"));
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onStatusClick("task-5"); });
    await vi.waitFor(() => expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "task-5",
      message: "database is locked",
    }));
    consoleError.mockRestore();
  });

  it("says so when the backend refuses a goal's toggle", async () => {
    const consoleError = vi.spyOn(console, "error").mockImplementation(() => undefined);
    vi.mocked(updateGoal).mockRejectedValueOnce(new Error("database is locked"));
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onStatusClick("goal-2"); });
    await vi.waitFor(() => expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "goal-2",
      message: "database is locked",
    }));
    consoleError.mockRestore();
  });
});

describe("useNodeActions — onCommitEdit", () => {
  it("says so when the backend refuses the rename, and leaves the editor open", async () => {
    // A refused rename used to leave the old title on the canvas with nothing said — which reads
    // exactly like a rename that worked and was undone.
    const consoleError = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const opts = makeOpts({ renameNode: vi.fn().mockRejectedValue(new Error("aspects are fixed")) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCommitEdit("task-5", "New title"); });
    await vi.waitFor(() => expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "task-5",
      message: expect.stringContaining("renameFailed"),
    }));
    expect(opts.setEditingNodeId).not.toHaveBeenCalledWith(null);
    consoleError.mockRestore();
  });

  it("calls setEditingNodeId(null) for an empty title without renaming", () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCommitEdit("task-5", "   "); });
    expect(opts.setEditingNodeId).toHaveBeenCalledWith(null);
    expect(opts.renameNode).not.toHaveBeenCalled();
  });

  it("calls renameNode with the trimmed title for a non-empty edit", async () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCommitEdit("task-5", "  My task  "); });
    await vi.waitFor(() => expect(opts.renameNode).toHaveBeenCalledWith("task-5", "task", "My task"));
  });
});

describe("useNodeActions — onCreateChild (Tab: always a Task)", () => {
  // One real node of every kind a Task may hang from, plus a Task occurrence, which hangs a new
  // Task on that one iteration.
  const TASK_PARENTS: ReadonlyArray<[string, NodeKind]> = [
    ["aspect-1", "aspect"],
    ["domain-3", "project"],
    ["goal-2", "goal"],
    ["task-5", "task"],
    ["commitment-7", "commitment"],
    ["habititem-flow_task-4-0-virtual", "task"],
  ];

  it.each(TASK_PARENTS)("creates a Task under %s (%s), selected and open for naming", async (id, kind) => {
    const newNode = mkNode("task-99", "task");
    const opts = makeOpts({ createNode: vi.fn().mockResolvedValue(newNode) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateChild(id); });
    await vi.waitFor(() => expect(opts.createNode).toHaveBeenCalledWith(id, kind, "task", ""));
    expect(opts.createChild).not.toHaveBeenCalled();
    expect(opts.selectNode).toHaveBeenCalledWith("task-99");
    expect(opts.setEditingNodeId).toHaveBeenCalledWith("task-99");
  });

  it("creates a Task under a Domain, whose default child used to be another Domain", async () => {
    const TREE = mkNode("root", "domain", [mkNode("domain-4", "domain")]);
    const opts = makeOpts({ tree: TREE });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateChild("domain-4"); });
    await vi.waitFor(() => expect(opts.createNode).toHaveBeenCalledWith("domain-4", "domain", "task", ""));
  });

  it.each<[string, NodeKind]>([
    ["domain-20", "tag"],
    ["info-21", "info"],
    ["expectation-22", "expectation"],
  ])("refuses %s (%s) by naming where a Task does go, and creates nothing", (id, kind) => {
    const TREE = mkNode("root", "domain", [mkNode("domain-3", "project", [mkNode(id, kind)])]);
    const opts = makeOpts({ tree: TREE });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateChild(id); });
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.createChild).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: id,
      message: [
        "warnings:typedChildRefused", "nodeKinds:task", `nodeKinds:${kind}`,
        "nodeKinds:aspect, nodeKinds:domain, nodeKinds:project, nodeKinds:goal, nodeKinds:task, nodeKinds:commitment",
      ].join(":"),
    });
  });

  it("says why a folded run of Habit history holds nothing", () => {
    const TREE = mkNode("root", "domain", [mkNode("domain-3", "project", [HABIT_RUN])]);
    const opts = makeOpts({ tree: TREE });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateChild("habitgroup-3-run"); });
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.createChild).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "habitgroup-3-run",
      message: expect.stringContaining("createUnderRepetition"),
    });
  });

  it("does nothing at all on the synthetic root", () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateChild("root"); });
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.showToast).not.toHaveBeenCalled();
  });

  it.each<[string, NodeKind]>([["flow-1", "flow"], ["flowtask-4", "flow_task"]])(
    "inside a Flow template (%s) creates a Task flow item, whatever the Flow's instance type",
    async (id, kind) => {
      const opts = makeOpts({ createNode: vi.fn().mockResolvedValue(mkNode("flowtask-99", "flow_task")) });
      const { result } = renderHook(() => useNodeActions(opts));
      act(() => { result.current.onCreateChild(id); });
      await vi.waitFor(() => expect(opts.createNode).toHaveBeenCalledWith(id, kind, "flow_task", ""));
      expect(opts.createChild).not.toHaveBeenCalled();
      expect(opts.selectNode).toHaveBeenCalledWith("flowtask-99");
      expect(opts.setEditingNodeId).toHaveBeenCalledWith("flowtask-99");
    },
  );

  it("says so when the backend refuses the Task", async () => {
    const consoleError = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const opts = makeOpts({ createNode: vi.fn().mockRejectedValue(new Error("nope")) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateChild("domain-3"); });
    await vi.waitFor(() => expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "domain-3",
      message: expect.stringContaining("createFailed"),
    }));
    consoleError.mockRestore();
  });
});

describe("useNodeActions — onCreateTypedChild (Shift+H: a Habit)", () => {
  it("opens the new-Habit editor under a parent a Flow may hang from", () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("goal-2", "habit"); });
    expect(opts.onNewHabit).toHaveBeenCalledWith("goal-2");
    expect(opts.onNewFlow).not.toHaveBeenCalled();
    expect(opts.createNode).not.toHaveBeenCalled();
  });

  it("refuses under a Task, naming the Habit and where a Flow does go", () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("task-5", "habit"); });
    expect(opts.onNewHabit).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "task-5",
      message: [
        "warnings:typedChildRefused", "nodeKinds:habit", "nodeKinds:task",
        "nodeKinds:aspect, nodeKinds:domain, nodeKinds:project, nodeKinds:goal",
      ].join(":"),
    });
  });

  it("refuses on a Habit occurrence, which cannot hold its own template", () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("habit-3-0-virtual", "habit"); });
    expect(opts.onNewHabit).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "habit-3-0-virtual",
      message: expect.stringContaining("createUnderOccurrenceRefused"),
    });
  });
});

describe("useNodeActions — onCreateTypedChild inside a Flow template", () => {
  const GOAL_ITEM = mkNode("flowgoal-5", "flow_goal");
  const COMMITMENT_FLOW = mkNode("flow-6", "flow", [], {
    flow: {
      instanceType: "commitment", targetType: null, targetId: null, durationN: null, durationKind: null,
      windowPart: null, windowTimeStart: null, windowTimeEnd: null, isHabit: false,
      rootPlanKind: null, rootPlanStart: null, rootPlanEnd: null, verdictWindowN: null, verdictWindowKind: null,
    },
  });
  const TREE = mkNode("root", "domain", [
    mkNode("domain-3", "project", [mkNode("flow-1", "flow", [FLOW_TASK_NODE, GOAL_ITEM]), COMMITMENT_FLOW]),
  ]);

  it.each<[string, NodeKind, "task" | "goal", NodeKind]>([
    ["flow-1", "flow", "task", "flow_task"],
    ["flow-1", "flow", "goal", "flow_goal"],
    ["flowtask-4", "flow_task", "task", "flow_task"],
    ["flowgoal-5", "flow_goal", "task", "flow_task"],
    ["flowgoal-5", "flow_goal", "goal", "flow_goal"],
    ["flow-6", "flow", "task", "flow_task"],
  ])("under %s (%s), Shift+%s creates a %s", async (id, kind, chord, itemKind) => {
    const opts = makeOpts({ tree: TREE, createNode: vi.fn().mockResolvedValue(mkNode("flowitem-99", itemKind)) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild(id, chord); });
    await vi.waitFor(() => expect(opts.createNode).toHaveBeenCalledWith(id, kind, itemKind, ""));
    expect(opts.selectNode).toHaveBeenCalledWith("flowitem-99");
    expect(opts.setEditingNodeId).toHaveBeenCalledWith("flowitem-99");
  });

  it.each<[string, NodeKind, "commitment" | "expectation", NodeKind]>([
    ["flow-1", "flow", "commitment", "flow_commitment"],
    ["flow-1", "flow", "expectation", "flow_expectation"],
    ["flowtask-4", "flow_task", "commitment", "flow_commitment"],
    ["flowgoal-5", "flow_goal", "expectation", "flow_expectation"],
  ])("under %s (%s), Shift+%s creates a %s inline", async (id, kind, chord, itemKind) => {
    const opts = makeOpts({ tree: TREE, createNode: vi.fn().mockResolvedValue(mkNode("flowitem-99", itemKind)) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild(id, chord); });
    await vi.waitFor(() => expect(opts.createNode).toHaveBeenCalledWith(id, kind, itemKind, ""));
    expect(opts.onNewCommitment).not.toHaveBeenCalled();
    expect(opts.setEditingNodeId).toHaveBeenCalledWith("flowitem-99");
  });

  it("refuses a Goal item under a Task item, naming where a Goal item does go", () => {
    const opts = makeOpts({ tree: TREE });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("flowtask-4", "goal"); });
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "flowtask-4",
      message: ["warnings:typedChildRefused", "nodeKinds:goal", "nodeKinds:flow_task", "nodeKinds:flow, nodeKinds:flow_goal"].join(":"),
    });
  });

  it("refuses a Goal item in a commitment Flow, which cannot hold a Goal", () => {
    const opts = makeOpts({ tree: TREE });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("flow-6", "goal"); });
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({ nodeId: "flow-6", message: "warnings:goalItemInCommitmentFlowRefused" });
  });

  it("outside a Flow, Shift+C still opens the Commitment editor and Shift+E still makes an Expectation", async () => {
    const opts = makeOpts({ tree: TREE, createNode: vi.fn().mockResolvedValue(mkNode("expectation-99", "expectation")) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("domain-3", "commitment"); });
    expect(opts.onNewCommitment).toHaveBeenCalledWith("domain-3");
    act(() => { result.current.onCreateTypedChild("domain-3", "expectation"); });
    await vi.waitFor(() => expect(opts.createNode).toHaveBeenCalledWith("domain-3", "project", "expectation", ""));
  });
});

describe("useNodeActions — onDelete", () => {
  it("refuses the whole selection out loud when one of its nodes is an Aspect", () => {
    // It used to filter the Aspect out and delete the rest without a word. A delete is destructive
    // where a paste is additive, so it refuses the gesture entirely — the repetition precedent.
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onDelete(["task-5", "aspect-1"]); });
    expect(opts.onRequestDelete).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "aspect-1",
      message: expect.stringContaining("deleteAspectRefused"),
    });
  });

  it("says why Delete on an Aspect alone does nothing, instead of being an inert key", () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onDelete(["aspect-1"]); });
    expect(opts.onRequestDelete).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "aspect-1",
      message: expect.stringContaining("deleteAspectRefused"),
    });
  });

  it("refuses a selection holding an Aspect, which is fixed, and says why", () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onDelete(["habit-3-0-virtual", "aspect-1", "task-5"]); });
    expect(opts.onRequestDelete).not.toHaveBeenCalled();
    const calls = vi.mocked(opts.showToast).mock.calls;
    expect(calls).toHaveLength(1);
    expect(calls[0]?.[0].message).toContain("deleteAspectRefused");
  });

  it("does not call onRequestDelete when every id has left the tree", () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onDelete(["task-404"]); });
    expect(opts.onRequestDelete).not.toHaveBeenCalled();
  });

  it("takes a Habit occurrence through the same confirmation — the backend archives it", () => {
    // An occurrence is a row (ADR 0008). Delete on one archives that repetition rather than taking
    // anything from the Habit's template, and it is asked for like any other delete.
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onDelete(["task-5", "habititem-flow_task-4-0-virtual"]); });
    expect(opts.onRequestDelete).toHaveBeenCalledWith(["task-5", "habititem-flow_task-4-0-virtual"]);
    expect(opts.showToast).not.toHaveBeenCalled();
  });

  it("says nothing and deletes normally when the selection is all real nodes", () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onDelete(["task-5", "goal-2"]); });
    expect(opts.onRequestDelete).toHaveBeenCalledWith(["task-5", "goal-2"]);
    expect(opts.showToast).not.toHaveBeenCalled();
  });
});

describe("useNodeActions — onPaste", () => {
  it("says so rather than failing quietly when a COPY of a Commitment is skipped", async () => {
    // There is no duplicate command for a Commitment — what a copy of a recorded Verdict means is
    // an open question — so the paste drops it. It is named, not swallowed.
    const clipboard = { operation: CLIPBOARD_OP.COPY, nodeIds: ["commitment-7"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });
    expect(opts.showToast).toHaveBeenCalledWith({ nodeId: "goal-2", message: expect.any(String) });
    expect(opts.pasteNodes).not.toHaveBeenCalled();
  });

  it("a CUT of a Commitment still moves it — only copying has no command", async () => {
    const clipboard = { operation: CLIPBOARD_OP.CUT, nodeIds: ["commitment-7"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });
    await vi.waitFor(() =>
      expect(opts.pasteNodes).toHaveBeenCalledWith([{ id: "commitment-7", kind: "commitment" }], "goal-2", "goal", 0, false),
    );
  });

  it("says so when the backend refuses the paste, instead of leaving an unchanged board", async () => {
    const consoleError = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const clipboard = { operation: CLIPBOARD_OP.CUT, nodeIds: ["task-5"] };
    const opts = makeOpts({
      clipboard,
      pasteNodes: vi.fn().mockRejectedValue({ kind: "invalid_request", message: "would create a cycle" }),
    });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });
    await vi.waitFor(() => expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "goal-2",
      message: expect.stringContaining("pasteFailed"),
    }));
    // The backend's own reason travels with it — a paste refused for a cycle and one refused for a
    // constraint must not read the same.
    const calls = vi.mocked(opts.showToast).mock.calls;
    expect(calls[calls.length - 1]?.[0].message).toContain("would create a cycle");
    consoleError.mockRestore();
  });

  it("ends a pasted cut as the paste is asked for, and brings it back when it is refused", async () => {
    const consoleError = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const clipboard = { operation: CLIPBOARD_OP.CUT, nodeIds: ["task-5"] };
    let refuse: (reason: Error) => void = () => undefined;
    const opts = makeOpts({
      clipboard,
      pasteNodes: vi.fn().mockReturnValue(new Promise<never>((_, reject) => { refuse = reject; })),
    });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });
    // Before the write has answered: the marks go as the nodes move.
    expect(opts.setClipboard).toHaveBeenLastCalledWith(null);
    await vi.waitFor(() => expect(opts.pasteNodes).toHaveBeenCalled());
    refuse(new Error("would create a cycle"));
    await vi.waitFor(() => expect(opts.setClipboard).toHaveBeenLastCalledWith(clipboard));
    consoleError.mockRestore();
  });

  it("a backend refusal is said in the same toast as the skip notice, after it", async () => {
    // Both come from one gesture and the store holds one pending toast, so the skips wait for the
    // paste to finish and are said together with the failure rather than taken off screen unsaid.
    const consoleError = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const clipboard = { operation: CLIPBOARD_OP.COPY, nodeIds: ["commitment-7", "task-5"] };
    const opts = makeOpts({
      clipboard,
      pasteNodes: vi.fn().mockRejectedValue(new Error("UNIQUE constraint failed")),
    });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });
    await vi.waitFor(() => expect(opts.showToast).toHaveBeenCalled());
    expect(opts.showToast).toHaveBeenCalledTimes(1);
    const message = vi.mocked(opts.showToast).mock.calls[0]?.[0].message ?? "";
    expect(message).toContain("pasteSkippedCommitment");
    expect(message).toContain("pasteFailed");
    expect(message.indexOf("pasteSkippedCommitment")).toBeLessThan(message.indexOf("pasteFailed"));
    consoleError.mockRestore();
  });

  it("refuses a paste onto a folded run of Habit history, once, rather than per clipboard node", () => {
    const TREE = mkNode("root", "domain", [mkNode("domain-3", "project", [TASK_NODE, GOAL_NODE, HABIT_RUN])]);
    const clipboard = { operation: CLIPBOARD_OP.CUT, nodeIds: ["task-5", "goal-2"] };
    const opts = makeOpts({ tree: TREE, clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("habitgroup-3-run"); });
    expect(opts.pasteNodes).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledTimes(1);
    expect(vi.mocked(opts.showToast).mock.calls[0]?.[0].message)
      .toContain("pasteOntoRepetitionRefused");
  });

  it("moves a cut row onto a Habit occurrence, which hangs it on that iteration", async () => {
    const clipboard = { operation: CLIPBOARD_OP.CUT, nodeIds: ["task-5"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("habit-3-0-virtual"); });
    await vi.waitFor(() => expect(opts.pasteNodes).toHaveBeenCalled());
  });

  it("refuses a copy onto a Habit occurrence, since a copy is made under a stored row", () => {
    const clipboard = { operation: CLIPBOARD_OP.COPY, nodeIds: ["task-5"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("habit-3-0-virtual"); });
    expect(opts.pasteNodes).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "habit-3-0-virtual",
      message: expect.stringContaining("pasteCopyOntoOccurrenceRefused"),
    });
  });

  it("does nothing when clipboard is null", () => {
    const opts = makeOpts({ clipboard: null });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("domain-3"); });
    expect(opts.pasteNodes).not.toHaveBeenCalled();
    expect(opts.pasteNodes).not.toHaveBeenCalled();
  });

  it("CUT moves clipboard nodes as children of the target", async () => {
    const clipboard = { operation: CLIPBOARD_OP.CUT, nodeIds: ["task-5"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });
    await vi.waitFor(() =>
      expect(opts.pasteNodes).toHaveBeenCalledWith([{ id: "task-5", kind: "task" }], "goal-2", "goal", 0, false),
    );
  });

  it("clears clipboard after a CUT paste", async () => {
    const clipboard = { operation: CLIPBOARD_OP.CUT, nodeIds: ["task-5"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });
    await vi.waitFor(() => expect(opts.setClipboard).toHaveBeenCalledWith(null));
  });

  it("COPY duplicates clipboard nodes as children of the target, and does not move them", async () => {
    const clipboard = { operation: CLIPBOARD_OP.COPY, nodeIds: ["task-5"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });
    await vi.waitFor(() =>
      expect(opts.pasteNodes).toHaveBeenCalledWith([{ id: "task-5", kind: "task" }], "goal-2", "goal", 0, true),
    );
  });

  it("does not clear clipboard after a COPY paste", async () => {
    const clipboard = { operation: CLIPBOARD_OP.COPY, nodeIds: ["task-5"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });
    await vi.waitFor(() => expect(opts.pasteNodes).toHaveBeenCalled());
    expect(opts.setClipboard).not.toHaveBeenCalled();
  });

  it("does not paste an aspect node — aspects cannot be reparented", async () => {
    const clipboard = { operation: CLIPBOARD_OP.COPY, nodeIds: ["aspect-1"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });
    await Promise.resolve();
    expect(opts.pasteNodes).not.toHaveBeenCalled();
    expect(opts.pasteNodes).not.toHaveBeenCalled();
  });

  it("pastes valid nodes alongside an aspect, skipping only the aspect, and toasts the skip", async () => {
    const clipboard = { operation: CLIPBOARD_OP.COPY, nodeIds: ["aspect-1", "task-5"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });
    await vi.waitFor(() => expect(opts.pasteNodes).toHaveBeenCalledWith([{ id: "task-5", kind: "task" }], "goal-2", "goal", 0, true));
    expect(opts.pasteNodes).toHaveBeenCalledTimes(1);
    expect(opts.showToast).toHaveBeenCalledWith({ nodeId: "goal-2", message: "pasteSkippedAspect:1" });
  });

  it("does not paste a Habit occurrence, which belongs to its iteration", async () => {
    const clipboard = { operation: CLIPBOARD_OP.COPY, nodeIds: ["habit-3-0-virtual"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });
    await Promise.resolve();
    expect(opts.pasteNodes).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({ nodeId: "goal-2", message: "pasteSkippedRepetition:1" });
  });

  // One toast per reason, and every reason its own sentence: "couldn't be pasted here" used to
  // cover all of them, sending the user to hunt for a different parent when the parent was fine.
  it("says the destination is wrong only when the destination really is wrong", async () => {
    const clipboard = { operation: CLIPBOARD_OP.COPY, nodeIds: ["domain-3"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });
    await Promise.resolve();
    expect(opts.pasteNodes).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "goal-2",
      message: refusedHere("project", "goal", 1, ["aspect", "project"]),
    });
  });

  // The headline case: "1 node couldn't be pasted here" named neither the Goal nor the rule about
  // Task parents, so the only thing it told the user to do was guess.
  it("names the Goal, the Task it was dropped on, and where a Goal does go", async () => {
    const clipboard = { operation: CLIPBOARD_OP.COPY, nodeIds: ["goal-2"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("task-5"); });
    await Promise.resolve();
    expect(opts.pasteNodes).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "task-5",
      message: refusedHere("goal", "task", 1, ["aspect", "domain", "project", "goal"]),
    });
  });

  // Two kinds refused by one destination are two different rules. Counting them together — "2
  // nodes couldn't be pasted here" — would state a rule that is true of neither.
  it("gives each refused kind its own sentence when one destination refuses two", async () => {
    const clipboard = { operation: CLIPBOARD_OP.COPY, nodeIds: ["goal-2", "domain-3"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("task-5"); });
    await Promise.resolve();
    expect(opts.pasteNodes).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledTimes(1);
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "task-5",
      message: [
        refusedHere("project", "task", 1, ["aspect", "project"]),
        refusedHere("goal", "task", 1, ["aspect", "domain", "project", "goal"]),
      ].join(" "),
    });
  });

  // Listing a flow item's legal parents would read "Flow, Goal, Task" — the labels real nodes use
  // — and so claim a Task cannot sit under a Task, which is false everywhere else in the app.
  it("sends a flow item dropped on a real node back inside its Flow", async () => {
    const clipboard = { operation: CLIPBOARD_OP.CUT, nodeIds: ["flowtask-4"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("task-5"); });
    await Promise.resolve();
    expect(opts.pasteNodes).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "task-5",
      message: [
        "pasteSkippedHereInFlow", "1", "nodeKinds:flow_task:1", "nodeKinds:task",
        "nodeKinds:flow, nodeKinds:flow_goal, nodeKinds:flow_task, nodeKinds:flow_commitment",
      ].join(":"),
    });
  });

  // Ordinary nodes kept out of a Flow are one line, whatever their kinds: listing where each does go
  // would name the labels the Flow's own items wear.
  it.each([
    [CLIPBOARD_OP.CUT, "flowtask-4", "pasteSkippedInsideFlowMoved"],
    [CLIPBOARD_OP.COPY, "flowtask-4", "pasteSkippedInsideFlowCopied"],
    [CLIPBOARD_OP.CUT, "flow-1", "pasteSkippedOntoFlowMoved"],
    [CLIPBOARD_OP.COPY, "flow-1", "pasteSkippedOntoFlowCopied"],
  ])("says once why a Flow keeps out a mixed selection (%s onto %s)", async (operation, target, key) => {
    const clipboard = { operation, nodeIds: ["goal-2", "domain-3", "task-5"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste(target); });
    await Promise.resolve();
    expect(opts.pasteNodes).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({ nodeId: target, message: `${key}:3:${target}` });
  });

  // What a canvas centres on: told as the paste starts, before the write is answered.
  it.each([
    [CLIPBOARD_OP.CUT, { ids: ["task-5"] }],
    [CLIPBOARD_OP.COPY, {}],
  ])("tells where a %s lands, counting only what is pasted", async (operation, ids) => {
    const clipboard = { operation, nodeIds: ["task-5", "aspect-1"] };
    const onLanding = vi.fn();
    const opts = makeOpts({ clipboard, onLanding });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });

    expect(onLanding).toHaveBeenCalledWith({
      targetId: "goal-2", position: 0, count: 1, ...ids, moved: expect.any(Promise),
    });
    await expect(onLanding.mock.calls[0]?.[0].moved).resolves.toBe(true);
  });

  it("says a refused paste didn't land", async () => {
    const onLanding = vi.fn();
    const opts = makeOpts({
      clipboard: { operation: CLIPBOARD_OP.CUT, nodeIds: ["task-5"] }, onLanding,
      pasteNodes: vi.fn().mockRejectedValue(new Error("no")),
    });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });

    await expect(onLanding.mock.calls[0]?.[0].moved).resolves.toBe(false);
  });

  it("lands nothing when everything is refused", () => {
    const onLanding = vi.fn();
    const opts = makeOpts({ clipboard: { operation: CLIPBOARD_OP.CUT, nodeIds: ["aspect-1"] }, onLanding });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });

    expect(onLanding).not.toHaveBeenCalled();
  });

  it("names the Commitment, not the destination, when a copied Commitment is refused", async () => {
    const clipboard = { operation: CLIPBOARD_OP.COPY, nodeIds: ["commitment-7"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });
    await Promise.resolve();
    expect(opts.pasteNodes).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({ nodeId: "goal-2", message: "pasteSkippedCommitment:1" });
  });

  it("says the copied node is gone when its id has left the tree", async () => {
    const clipboard = { operation: CLIPBOARD_OP.COPY, nodeIds: ["task-404"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });
    await Promise.resolve();
    expect(opts.pasteNodes).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({ nodeId: "goal-2", message: "pasteSkippedGone:1" });
  });

  // A second showToast would overwrite the first, so a mixed selection has to arrive as one message
  // — and it still pastes the nodes that were legal.
  it("reports both reasons in one toast when a selection hits two, and pastes the rest", async () => {
    const clipboard = { operation: CLIPBOARD_OP.COPY, nodeIds: ["aspect-1", "commitment-7", "task-5"] };
    const opts = makeOpts({ clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });
    await vi.waitFor(() => expect(opts.pasteNodes).toHaveBeenCalledWith([{ id: "task-5", kind: "task" }], "goal-2", "goal", 0, true));
    expect(opts.pasteNodes).toHaveBeenCalledTimes(1);
    expect(opts.showToast).toHaveBeenCalledTimes(1);
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "goal-2",
      message: "pasteSkippedAspect:1 pasteSkippedCommitment:1",
    });
  });

  it("copies a flow item back into its own template", async () => {
    const opts = makeOpts({ clipboard: { operation: CLIPBOARD_OP.COPY, nodeIds: ["flowtask-4"] } });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("flow-1"); });
    await vi.waitFor(() =>
      expect(opts.pasteNodes).toHaveBeenCalledWith([{ id: "flowtask-4", kind: "flow_task" }], "flow-1", "flow", 1, true),
    );
    expect(opts.showToast).not.toHaveBeenCalled();
  });

  it("refuses a flow item copied into a DIFFERENT flow, but CUT still moves it", async () => {
    const copyOpts = makeOpts({ clipboard: { operation: CLIPBOARD_OP.COPY, nodeIds: ["flowtask-4"] } });
    const { result: copyResult } = renderHook(() => useNodeActions(copyOpts));
    act(() => { copyResult.current.onPaste("flow-2"); });
    await Promise.resolve();
    // Its Cycle Scope is an offset into flow-1's window, which flow-2's window does not share.
    expect(copyOpts.pasteNodes).not.toHaveBeenCalled();
    expect(copyOpts.showToast).toHaveBeenCalledWith({ nodeId: "flow-2", message: "pasteSkippedOtherFlow:1" });

    const cutOpts = makeOpts({ clipboard: { operation: CLIPBOARD_OP.CUT, nodeIds: ["flowtask-4"] } });
    const { result: cutResult } = renderHook(() => useNodeActions(cutOpts));
    act(() => { cutResult.current.onPaste("flow-2"); });
    await vi.waitFor(() =>
      expect(cutOpts.pasteNodes).toHaveBeenCalledWith([{ id: "flowtask-4", kind: "flow_task" }], "flow-2", "flow", 0, false),
    );
  });

  it("copies a whole Flow onto any parent a Flow may hang from", async () => {
    const flow = mkNode("flow-5", "flow");
    const tree = mkNode("root", "domain", [mkNode("domain-5", "project", [flow]), mkNode("goal-2", "goal")]);
    const copyOpts = makeOpts({ tree, clipboard: { operation: CLIPBOARD_OP.COPY, nodeIds: ["flow-5"] } });
    const { result: copyResult } = renderHook(() => useNodeActions(copyOpts));
    act(() => { copyResult.current.onPaste("goal-2"); });
    await vi.waitFor(() =>
      expect(copyOpts.pasteNodes).toHaveBeenCalledWith([{ id: "flow-5", kind: "flow" }], "goal-2", "goal", 0, true),
    );
    expect(copyOpts.showToast).not.toHaveBeenCalled();

    const cutOpts = makeOpts({ tree, clipboard: { operation: CLIPBOARD_OP.CUT, nodeIds: ["flow-5"] } });
    const { result: cutResult } = renderHook(() => useNodeActions(cutOpts));
    act(() => { cutResult.current.onPaste("goal-2"); });
    await vi.waitFor(() =>
      expect(cutOpts.pasteNodes).toHaveBeenCalledWith([{ id: "flow-5", kind: "flow" }], "goal-2", "goal", 0, false),
    );
  });

  // A flow and a domain can share a database id, so a paste that moves "flow-5" must name the
  // flow — by id and by kind — and must move nothing else.
  it("cuts and pastes a flow as the flow, moving no other node", async () => {
    const flow = mkNode("flow-5", "flow");
    const target = mkNode("goal-2", "goal");
    const tree = mkNode("root", "domain", [mkNode("domain-5", "project", [flow]), target]);
    const clipboard = { operation: CLIPBOARD_OP.CUT, nodeIds: ["flow-5"] };
    const opts = makeOpts({ tree, clipboard });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onPaste("goal-2"); });
    await vi.waitFor(() => expect(opts.pasteNodes).toHaveBeenCalledWith([{ id: "flow-5", kind: "flow" }], "goal-2", "goal", 0, false));
    expect(opts.pasteNodes).toHaveBeenCalledTimes(1);
  });

  // The skip only the copy can report: a row hung on a Habit occurrence inside the copied subtree.
  // The backend leaves it behind and says so; the paste names it rather than letting the copy come
  // out quietly smaller than what was copied.
  describe("a row on a Habit occurrence, left behind by the copy", () => {
    const carrier = mkNode("goal-6", "goal", [mkNode("task-9", "task")]);
    const destination = mkNode("goal-2", "goal");
    const tree = mkNode("root", "domain", [mkNode("domain-5", "project", [carrier, destination])]);
    const reported = [
      { child_type: "task" as const, child_id: storedRowId(11), title: "buy milk" },
      { child_type: "info" as const, child_id: storedRowId(12), title: "oat, not soy" },
    ];

    /** What the stubbed `t` makes of the sentence: the frame, the count, then the names. */
    function leftBehind(count: number, ...names: string[]): string {
      return ["pasteSkippedOccurrenceChild", String(count), names.join(", ")].join(":");
    }
    const named = (title: string) => `warnings:pasteSkippedName:${title}`;

    it("names what the copy reported it could not carry, once the copy has landed", async () => {
      const opts = makeOpts({
        tree,
        clipboard: { operation: CLIPBOARD_OP.COPY, nodeIds: ["goal-6"] },
        pasteNodes: vi.fn().mockResolvedValue(reported),
      });
      const { result } = renderHook(() => useNodeActions(opts));
      act(() => { result.current.onPaste("goal-2"); });
      await vi.waitFor(() => expect(opts.showToast).toHaveBeenCalled());
      expect(opts.pasteNodes).toHaveBeenCalledWith([{ id: "goal-6", kind: "goal" }], "goal-2", "goal", 0, true);
      // One toast for two rows, not one each: the store holds a single pending notice.
      expect(opts.showToast).toHaveBeenCalledTimes(1);
      expect(opts.showToast).toHaveBeenCalledWith({
        nodeId: "goal-2",
        message: leftBehind(2, named("buy milk"), named("oat, not soy")),
      });
    });

    it("says nothing when the copy left nothing behind", async () => {
      const opts = makeOpts({ tree, clipboard: { operation: CLIPBOARD_OP.COPY, nodeIds: ["goal-6"] } });
      const { result } = renderHook(() => useNodeActions(opts));
      act(() => { result.current.onPaste("goal-2"); });
      await vi.waitFor(() => expect(opts.pasteNodes).toHaveBeenCalledTimes(1));
      await Promise.resolve();
      expect(opts.showToast).not.toHaveBeenCalled();
    });

    // Composition: a refusal and a left-behind row arrive in the same message, or the second
    // showToast would take the first off screen unsaid.
    it("reports it alongside a refusal the same paste tripped", async () => {
      const clipboard = { operation: CLIPBOARD_OP.COPY, nodeIds: ["goal-6", "aspect-1"] };
      const opts = makeOpts({
        tree: mkNode("root", "domain", [
          mkNode("domain-5", "project", [carrier, destination, mkNode("aspect-1", "aspect")]),
        ]),
        clipboard,
        pasteNodes: vi.fn().mockResolvedValue(reported.slice(0, 1)),
      });
      const { result } = renderHook(() => useNodeActions(opts));
      act(() => { result.current.onPaste("goal-2"); });
      await vi.waitFor(() => expect(opts.showToast).toHaveBeenCalled());
      expect(opts.showToast).toHaveBeenCalledTimes(1);
      expect(opts.showToast).toHaveBeenCalledWith({
        nodeId: "goal-2",
        message: `pasteSkippedAspect:1 ${leftBehind(1, named("buy milk"))}`,
      });
    });
  });
});

describe("useNodeActions — onInsertParent", () => {
  it("says why nothing can be inserted above an Aspect, instead of being an inert key", () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onInsertParent("aspect-1"); });
    expect(opts.createChild).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "aspect-1",
      message: expect.stringContaining("insertParentAspectRefused"),
    });
  });

  it("says so when the backend refuses the gesture", async () => {
    const consoleError = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const opts = makeOpts({ insertParent: vi.fn().mockRejectedValue(new Error("no such parent")) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onInsertParent("task-5"); });
    await vi.waitFor(() => expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "task-5",
      message: expect.stringContaining("insertParentFailed"),
    }));
    consoleError.mockRestore();
  });

  it("does nothing when the node's parent is root", () => {
    const opts = makeOpts({ tree: mkNode("root", "domain", [TASK_NODE]) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onInsertParent("task-5"); });
    expect(opts.insertParent).not.toHaveBeenCalled();
  });

  it("creates a child of the parent, then moves the node under it", async () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onInsertParent("task-5"); });
    await vi.waitFor(() => expect(opts.setEditingNodeId).toHaveBeenCalledWith("domain-99"));
    // One gesture operation makes the parent and moves the node under it.
    expect(opts.insertParent).toHaveBeenCalledWith("task-5", "task", "domain-3", "project");
    expect(opts.selectNode).toHaveBeenCalledWith("domain-99");
  });
});

describe("useNodeActions — onCreateSibling", () => {
  it("says why there is no new Aspect to create alongside this one", () => {
    const opts = makeOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateSibling("aspect-1"); });
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "aspect-1",
      message: expect.stringContaining("siblingAspectRefused"),
    });
  });

  it("says so when the backend refuses the sibling", async () => {
    const consoleError = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const opts = makeOpts({ createNode: vi.fn().mockRejectedValue(new Error("CHECK constraint failed")) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateSibling("task-5"); });
    await vi.waitFor(() => expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "task-5",
      message: expect.stringContaining("createFailed"),
    }));
    consoleError.mockRestore();
  });

  it("creates a sibling of the same kind under the same parent", async () => {
    const newNode = mkNode("task-99", "task");
    const opts = makeOpts({ createNode: vi.fn().mockResolvedValue(newNode) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateSibling("task-5"); });
    await vi.waitFor(() =>
      expect(opts.createNode).toHaveBeenCalledWith("domain-3", "project", "task", "", "inherit"),
    );
    expect(opts.selectNode).toHaveBeenCalledWith("task-99");
  });

  it("carries the source task's own Agentic flag onto the sibling", async () => {
    const opts = makeOpts({ createNode: vi.fn().mockResolvedValue(mkNode("task-99", "task")) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateSibling("task-10"); });
    await vi.waitFor(() =>
      expect(opts.createNode).toHaveBeenCalledWith("domain-3", "project", "task", "", "yes"),
    );
  });

  it("carries an explicit Not agentic over too — it is an answer, not an absence", async () => {
    const opts = makeOpts({ createNode: vi.fn().mockResolvedValue(mkNode("task-99", "task")) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateSibling("task-11"); });
    await vi.waitFor(() =>
      expect(opts.createNode).toHaveBeenCalledWith("domain-3", "project", "task", "", "no"),
    );
  });

  it("copies the stored flag, not the resolved one: a source that merely inherits yes stays unset", async () => {
    const opts = makeOpts({ createNode: vi.fn().mockResolvedValue(mkNode("task-99", "task")) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateSibling("task-12"); });
    // "inherit", never "yes" — freezing the inherited value here would cut the sibling off from
    // the ancestor deciding for it, and the ordinary downward rule already gives it that yes.
    await vi.waitFor(() =>
      expect(opts.createNode).toHaveBeenCalledWith("domain-3", "project", "task", "", "inherit"),
    );
  });

  it("sends no Agentic seed for a kind that has no such flag", async () => {
    const opts = makeOpts({ createNode: vi.fn().mockResolvedValue(mkNode("goal-99", "goal")) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateSibling("goal-2"); });
    await vi.waitFor(() =>
      expect(opts.createNode).toHaveBeenCalledWith("domain-3", "project", "goal", "", undefined),
    );
  });
});

describe("useNodeActions — onCreateTypedChild", () => {
  const TAG = mkNode("domain-20", "tag");
  const DOMAIN = mkNode("domain-21", "domain");
  const INFO = mkNode("info-1", "info");
  // A Habit whose instances are Goals draws its iteration root as a `goal`. That is what made
  // Shift+F on one pass a kind-only check: a Flow may sit under a Goal.
  const GOAL_OCCURRENCE = mkNode("habit-3-0-virtual", "goal", [], {
    ...occurrenceRow({ habitId: 3, itemType: "flow_root", itemId: 3, cycleId: 0 }),
  });
  const CONTAINER = mkNode("domain-3", "project", [TASK_NODE, GOAL_NODE, COMMITMENT_NODE, TAG, DOMAIN, INFO, FLOW_NODE, GOAL_OCCURRENCE, HABIT_RUN]);
  const TREE = mkNode("root", "domain", [CONTAINER]);

  function typedOpts(overrides: Partial<Parameters<typeof useNodeActions>[0]> = {}) {
    return makeOpts({ tree: TREE, ...overrides });
  }

  it("creates a Goal under a Project and puts the new node straight into rename", async () => {
    const opts = typedOpts({ createNode: vi.fn().mockResolvedValue(mkNode("goal-99", "goal")) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("domain-3", "goal"); });
    await vi.waitFor(() => expect(opts.createNode).toHaveBeenCalledWith("domain-3", "project", "goal", ""));
    expect(opts.selectNode).toHaveBeenCalledWith("goal-99");
    expect(opts.setEditingNodeId).toHaveBeenCalledWith("goal-99");
    expect(opts.showToast).not.toHaveBeenCalled();
  });

  it("creates a Task under a Commitment", async () => {
    const opts = typedOpts({ createNode: vi.fn().mockResolvedValue(mkNode("task-99", "task")) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("commitment-7", "task"); });
    await vi.waitFor(() => expect(opts.createNode).toHaveBeenCalledWith("commitment-7", "commitment", "task", ""));
  });

  it("creates an Info under a Task", async () => {
    const opts = typedOpts({ createNode: vi.fn().mockResolvedValue(mkNode("info-99", "info")) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("task-5", "info"); });
    await vi.waitFor(() => expect(opts.createNode).toHaveBeenCalledWith("task-5", "task", "info", ""));
  });

  it("refuses a Goal under a Task with a toast naming the rule, and creates nothing", () => {
    const opts = typedOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("task-5", "goal"); });
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "task-5",
      message: expect.stringContaining("typedChildRefused"),
    });
  });

  it("refuses a Flow under a Task — a Flow hangs from an Aspect, Domain, Project or Goal", () => {
    const opts = typedOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("task-5", "flow"); });
    expect(opts.onNewFlow).not.toHaveBeenCalled();
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledTimes(1);
  });

  it("refuses a Domain under a Task", () => {
    const opts = typedOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("task-5", "domain"); });
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledTimes(1);
  });

  it("refuses a Project under a Domain — a Project needs an Aspect or a Project", () => {
    const opts = typedOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("domain-21", "project"); });
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledTimes(1);
  });

  it("creates an Info under a Tag — the one kind a label holds", async () => {
    const opts = typedOpts({ createNode: vi.fn().mockResolvedValue(mkNode("info-99", "info")) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("domain-20", "info"); });
    await vi.waitFor(() => expect(opts.createNode).toHaveBeenCalledWith("domain-20", "tag", "info", ""));
    expect(opts.showToast).not.toHaveBeenCalled();
  });

  it("refuses every other kind under a Tag", () => {
    const opts = typedOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("domain-20", "task"); });
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledTimes(1);
  });

  it("refuses a real node under a Flow, whose children are its own items", () => {
    const opts = typedOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("flow-1", "info"); });
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledTimes(1);
  });

  it("opens the Flow editor rather than creating a blank Flow row", () => {
    const opts = typedOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("domain-3", "flow"); });
    expect(opts.onNewFlow).toHaveBeenCalledWith("domain-3");
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.showToast).not.toHaveBeenCalled();
  });

  // Shift+C used to post a bare commitment with no Time Scope, which the backend refuses when
  // nothing above the parent is scoped — a chord whose only outcome was a refusal toast. It now
  // opens the editor, where the window can be set before anything is written.
  it("opens the Commitment editor rather than creating a windowless Commitment row", () => {
    const opts = typedOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("domain-3", "commitment"); });
    expect(opts.onNewCommitment).toHaveBeenCalledWith("domain-3");
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.showToast).not.toHaveBeenCalled();
  });

  // The parent check still runs first: the editor is not opened on a parent that could never hold
  // a commitment, because the refusal is about placement, not about the window.
  it("refuses a Commitment under a Tag without opening the editor", () => {
    const opts = typedOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("domain-20", "commitment"); });
    expect(opts.onNewCommitment).not.toHaveBeenCalled();
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledTimes(1);
  });

  it("says so when the backend refuses the creation, instead of failing where nobody is looking", async () => {
    const consoleError = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const opts = typedOpts({ createNode: vi.fn().mockRejectedValue(new Error("CHECK constraint failed")) });
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("task-5", "info"); });
    await vi.waitFor(() => expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "task-5",
      message: expect.stringContaining("createFailed"),
    }));
    expect(opts.selectNode).not.toHaveBeenCalled();
    consoleError.mockRestore();
  });

  it("does nothing for a node that is not in the tree", () => {
    const opts = typedOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("task-404", "task"); });
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.showToast).not.toHaveBeenCalled();
  });

  it("does nothing on the synthetic root, which has no row behind it", () => {
    const opts = typedOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("root", "domain"); });
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.showToast).not.toHaveBeenCalled();
  });

  // Shift+F used to reach the Flow editor on a virtual occurrence and post a parent id of `NaN`,
  // because the rule was asked about the occurrence's *kind* — `goal`, which does hold Flows.
  it("refuses a Flow on a virtual Habit occurrence instead of opening the editor on a NaN parent", () => {
    const opts = typedOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("habit-3-0-virtual", "flow"); });
    expect(opts.onNewFlow).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "habit-3-0-virtual",
      message: expect.stringContaining("createUnderOccurrenceRefused"),
    });
  });

  // The other half of the same rule: an occurrence does hold children of its own, so the four
  // kinds its attachment path can write are not refused with it.
  it("still opens the Commitment editor on a virtual Habit occurrence", () => {
    const opts = typedOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("habit-3-0-virtual", "commitment"); });
    expect(opts.onNewCommitment).toHaveBeenCalledWith("habit-3-0-virtual");
    expect(opts.showToast).not.toHaveBeenCalled();
  });

  it("refuses a Task on a folded run of Habit history, which is drawn rather than stored", () => {
    const opts = typedOpts();
    const { result } = renderHook(() => useNodeActions(opts));
    act(() => { result.current.onCreateTypedChild("habitgroup-3-run", "task"); });
    expect(opts.createNode).not.toHaveBeenCalled();
    expect(opts.showToast).toHaveBeenCalledWith({
      nodeId: "habitgroup-3-run",
      message: expect.stringContaining("createUnderRepetition"),
    });
  });
});
