import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { renderHook, act } from "@testing-library/react";
import { useDrag } from "./use-drag";
import type { MindmapNode, NodeKind } from "@/utils/tree-layout";

function node(id: string, kind: NodeKind, children: MindmapNode[] = [], position = 0): MindmapNode {
  return { id, rowId: id, kind, title: id, position, tagIds: [], children };
}

const TREE = node("root", "domain", [
  node("aspect", "aspect", [
    node("p1", "project", [node("t1", "task", [node("t1a", "task")]), node("t2", "task")]),
    node("p2", "project", [node("t3", "task", [], 4)]),
  ]),
]);

/** What `elementFromPoint` answers with: the drawn node the pointer is over. */
let under: string | null = null;

beforeEach(() => {
  under = null;
  document.elementFromPoint = () => {
    if (under === null) return null;
    const element = document.createElement("div");
    element.setAttribute("data-node-id", under);
    return element;
  };
});

afterEach(() => { vi.useRealTimers(); });

function setup(selected: string[] = []) {
  const onDrop = vi.fn();
  const { result } = renderHook(() =>
    useDrag({ tree: TREE, drawnTree: TREE, selectedNodeIds: new Set(selected), onDrop }));
  return { result, onDrop };
}

function mouse(type: "mousemove" | "mouseup", x: number): void {
  act(() => { window.dispatchEvent(new MouseEvent(type, { clientX: x, clientY: 0 })); });
}

function drag(result: ReturnType<typeof setup>["result"], grabbed: string, target: string | null): void {
  act(() => { result.current.onDragStart(grabbed, 0, 0); });
  under = target;
  mouse("mousemove", 50);
}

describe("useDrag", () => {
  it("moves the whole selection when a selected node is dragged", () => {
    const { result, onDrop } = setup(["t2", "t1"]);

    drag(result, "t2", "p2");
    expect(result.current.dragTargetId).toBe("p2");
    expect(result.current.dragCount).toBe(2);
    expect([...result.current.dragSourceIds]).toEqual(["t1", "t2"]);
    mouse("mouseup", 50);

    expect(onDrop).toHaveBeenCalledWith({ ids: ["t1", "t2"], targetId: "p2", position: 5, refusals: [] });
  });

  it("moves only the grabbed node when it is not selected", () => {
    const { result, onDrop } = setup(["t1"]);

    drag(result, "t2", "p2");
    expect(result.current.dragCount).toBe(1);
    mouse("mouseup", 50);

    expect(onDrop).toHaveBeenCalledWith({ ids: ["t2"], targetId: "p2", position: 5, refusals: [] });
  });

  it("carries the selected ancestor of a grabbed nested node", () => {
    const { result } = setup(["t1", "t1a"]);

    drag(result, "t1a", "p2");

    expect(result.current.dragSourceId).toBe("t1");
    expect(result.current.dragCount).toBe(1);
  });

  it("counts the nodes already under the target after the others, not among them", () => {
    const { result, onDrop } = setup(["t1", "t3"]);

    drag(result, "t1", "p2");
    mouse("mouseup", 50);

    expect(onDrop).toHaveBeenCalledWith({ ids: ["t1", "t3"], targetId: "p2", position: 0, refusals: [] });
  });

  it("lights no target that takes none of the selection, and drops nothing", () => {
    const { result, onDrop } = setup(["t1", "t2"]);

    drag(result, "t1", "t1a");
    expect(result.current.dragTargetId).toBeNull();
    mouse("mouseup", 50);

    expect(onDrop).not.toHaveBeenCalled();
  });

  it("swallows the click the browser makes of a drag, so the selection survives it", () => {
    vi.useFakeTimers();
    const { result } = setup(["t1", "t2"]);
    const clicked = vi.fn();
    document.body.addEventListener("click", clicked);

    drag(result, "t1", "p2");
    mouse("mouseup", 50);
    document.body.click();
    expect(clicked).not.toHaveBeenCalled();

    vi.runAllTimers();
    document.body.click();
    expect(clicked).toHaveBeenCalledTimes(1);
    document.body.removeEventListener("click", clicked);
  });

  it("leaves a plain press and release a click", () => {
    const { result } = setup(["t1", "t2"]);
    const clicked = vi.fn();
    document.body.addEventListener("click", clicked);

    act(() => { result.current.onDragStart("t1", 0, 0); });
    mouse("mouseup", 1);
    document.body.click();

    expect(clicked).toHaveBeenCalledTimes(1);
    document.body.removeEventListener("click", clicked);
  });
});
