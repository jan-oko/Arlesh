import { describe, it, expect } from "vitest";
import { carriedNodeIds, planDrop } from "./drag-plan";
import { PASTE_REFUSAL } from "./paste-refusal";
import type { MindmapNode, NodeKind } from "./tree-layout";

function node(id: string, kind: NodeKind, children: MindmapNode[] = [], extra: Partial<MindmapNode> = {}): MindmapNode {
  return { id, rowId: id, kind, title: id, position: 0, tagIds: [], children, ...extra };
}

// root ─┬─ aspect ─┬─ p1 ─┬─ t1 ── t1a
//       │          │      └─ t2
//       │          └─ p2
const OCCURRENCE = node("occ", "task", [], {
  capabilities: { delete: true, copy: false, drag: true, compound: true, dependencies: true },
});
const FOLD = node("fold", "task", [], { virtual: true });
const TREE = node("root", "domain", [
  node("aspect", "aspect", [
    node("p1", "project", [
      node("t1", "task", [node("t1a", "task")]),
      node("t2", "task"),
      OCCURRENCE,
    ]),
    node("p2", "project"),
  ]),
]);
const DRAWN = node("root", "domain", [FOLD]);

const plan = (sources: string[], target: string) => planDrop(TREE, DRAWN, sources, target);

describe("planDrop", () => {
  it("moves every source, in board order rather than the order they were clicked", () => {
    expect(plan(["t2", "t1"], "p2")).toEqual({ moving: ["t1", "t2"], refusals: [] });
  });

  it("moves only the topmost of nested sources", () => {
    expect(plan(["t1a", "t1"], "p2")).toEqual({ moving: ["t1"], refusals: [] });
  });

  it("leaves behind what can't go there, and names each", () => {
    expect(plan(["aspect", "t2", "fold"], "p2")).toEqual({
      moving: ["t2"],
      refusals: [{ reason: PASTE_REFUSAL.ASPECT }, { reason: PASTE_REFUSAL.REPETITION }],
    });
  });

  it("leaves ordinary nodes out of a Flow, for one reason whatever their kinds", () => {
    const flows = node("root", "domain", [
      node("p1", "project", [
        node("t1", "task"),
        node("i1", "info"),
        node("f", "flow", [node("f-goal", "flow_goal"), node("f-task", "flow_task")]),
      ]),
    ]);

    expect(planDrop(flows, flows, ["f-task", "t1", "i1"], "f-goal")).toEqual({
      moving: ["f-task"],
      refusals: [{ reason: PASTE_REFUSAL.INTO_FLOW }, { reason: PASTE_REFUSAL.INTO_FLOW }],
    });
  });

  it("says nothing about a source that travels with a moving ancestor", () => {
    expect(plan(["p1", "occ"], "p2")).toEqual({ moving: ["p1"], refusals: [] });
  });

  it("takes no drop when nothing can go there", () => {
    expect(plan(["aspect", "occ"], "p2")).toBeNull();
  });

  it("takes no drop on a moving node or beneath one", () => {
    expect(plan(["t1", "t2"], "t1")).toBeNull();
    expect(plan(["t1", "t2"], "t1a")).toBeNull();
  });

  it("takes no drop on a drawing, which has no row to hang anything on", () => {
    expect(planDrop(TREE, DRAWN, ["t1"], "fold")).toBeNull();
  });

  it("keeps a node already under the target without an error", () => {
    expect(plan(["t1", "p2"], "p1")).toEqual({ moving: ["t1", "p2"], refusals: [] });
  });
});

describe("carriedNodeIds", () => {
  it("is the topmost of the nodes that could move somewhere", () => {
    expect(carriedNodeIds(TREE, ["aspect", "t1a", "t1", "occ", "fold", "p2"])).toEqual(["t1", "p2"]);
  });
});
