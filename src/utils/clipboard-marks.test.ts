import { describe, expect, it } from "vitest";
import { clipboardNodeIds, drawnMarks, listedClipboardNodes, remainingClipboardIds } from "./clipboard-marks";
import type { MindmapNode } from "@/utils/tree-layout";

function node(id: string, children: MindmapNode[] = []): MindmapNode {
  return { id, kind: "task", title: id, position: 0, tagIds: [], children };
}

// root ─ a ─ a1 ─ a2
//      └ b ─ b1
const tree = node("root", [node("a", [node("a1", [node("a2")])]), node("b", [node("b1")])]);
const ids = (...values: string[]) => new Set(values);

describe("clipboardNodeIds", () => {
  it("is the nodes of a cut or a copy", () => {
    expect([...clipboardNodeIds({ operation: "cut", nodeIds: ["a", "b"] })]).toEqual(["a", "b"]);
    expect([...clipboardNodeIds({ operation: "copy", nodeIds: ["a"] })]).toEqual(["a"]);
  });

  it("is empty for nothing", () => {
    expect(clipboardNodeIds(null).size).toBe(0);
  });
});

describe("drawnMarks", () => {
  it("marks a cut node and everything beneath it", () => {
    expect([...drawnMarks(tree, tree, ids("a"))].sort()).toEqual(["a", "a1", "a2"]);
  });

  it("marks nothing when nothing is cut", () => {
    expect(drawnMarks(tree, tree, ids()).size).toBe(0);
  });

  it("marks a whole entered subtree that sits beneath a cut node", () => {
    const entered = node("a1", [node("a2")]);
    expect([...drawnMarks(tree, entered, ids("a"))].sort()).toEqual(["a1", "a2"]);
  });

  it("marks what is drawn beneath a cut node but not loaded, such as a folded run", () => {
    const drawn = node("root", [node("a", [node("fold", [node("a1")])])]);
    expect(drawnMarks(tree, drawn, ids("a")).has("fold")).toBe(true);
  });
});

describe("listedClipboardNodes", () => {
  it("lists only the cut nodes, in tree order", () => {
    expect(listedClipboardNodes(tree, ids("b", "a")).map((n) => n.id)).toEqual(["a", "b"]);
  });

  it("leaves out a cut node beneath another cut one", () => {
    expect(listedClipboardNodes(tree, ids("a2", "a")).map((n) => n.id)).toEqual(["a"]);
  });
});

describe("remainingClipboardIds", () => {
  it("drops a cut node that is no longer on the board", () => {
    expect(remainingClipboardIds(tree, ["a", "gone", "b1"])).toEqual(["a", "b1"]);
  });
});
