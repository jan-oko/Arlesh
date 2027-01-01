import { describe, expect, it } from "vitest";
import { cutNodeIds, drawnCutMarks, listedCutNodes, remainingCutIds } from "./cut-marks";
import type { MindmapNode } from "@/utils/tree-layout";

function node(id: string, children: MindmapNode[] = []): MindmapNode {
  return { id, kind: "task", title: id, position: 0, tagIds: [], children };
}

// root ─ a ─ a1 ─ a2
//      └ b ─ b1
const tree = node("root", [node("a", [node("a1", [node("a2")])]), node("b", [node("b1")])]);
const ids = (...values: string[]) => new Set(values);

describe("cutNodeIds", () => {
  it("is the nodes of a cut", () => {
    expect([...cutNodeIds({ operation: "cut", nodeIds: ["a", "b"] })]).toEqual(["a", "b"]);
  });

  it("is empty for a copy, and for nothing", () => {
    expect(cutNodeIds({ operation: "copy", nodeIds: ["a"] }).size).toBe(0);
    expect(cutNodeIds(null).size).toBe(0);
  });
});

describe("drawnCutMarks", () => {
  it("marks a cut node and everything beneath it", () => {
    expect([...drawnCutMarks(tree, tree, ids("a"))].sort()).toEqual(["a", "a1", "a2"]);
  });

  it("marks nothing when nothing is cut", () => {
    expect(drawnCutMarks(tree, tree, ids()).size).toBe(0);
  });

  it("marks a whole entered subtree that sits beneath a cut node", () => {
    const entered = node("a1", [node("a2")]);
    expect([...drawnCutMarks(tree, entered, ids("a"))].sort()).toEqual(["a1", "a2"]);
  });

  it("marks what is drawn beneath a cut node but not loaded, such as a folded run", () => {
    const drawn = node("root", [node("a", [node("fold", [node("a1")])])]);
    expect(drawnCutMarks(tree, drawn, ids("a")).has("fold")).toBe(true);
  });
});

describe("listedCutNodes", () => {
  it("lists only the cut nodes, in tree order", () => {
    expect(listedCutNodes(tree, ids("b", "a")).map((n) => n.id)).toEqual(["a", "b"]);
  });

  it("leaves out a cut node beneath another cut one", () => {
    expect(listedCutNodes(tree, ids("a2", "a")).map((n) => n.id)).toEqual(["a"]);
  });
});

describe("remainingCutIds", () => {
  it("drops a cut node that is no longer on the board", () => {
    expect(remainingCutIds(tree, ["a", "gone", "b1"])).toEqual(["a", "b1"]);
  });
});
