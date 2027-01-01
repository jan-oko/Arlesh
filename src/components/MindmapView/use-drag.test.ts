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

/** A mouse event; a move holds the left button unless `buttons` says otherwise. */
function mouse(type: "mousemove" | "mouseup" | "mousedown", x: number, init: MouseEventInit = {}): void {
  act(() => {
    window.dispatchEvent(new MouseEvent(type, { clientX: x, clientY: 0, buttons: type === "mouseup" ? 0 : 1, ...init }));
  });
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

  it("ends without dropping when a move arrives with no button held", () => {
    const { result, onDrop } = setup(["t1", "t2"]);

    drag(result, "t1", "p2");
    mouse("mousemove", 60, { buttons: 0 });

    expect(result.current.dragSourceId).toBeNull();
    expect(result.current.ghost.getState().at).toBeNull();
    mouse("mouseup", 60);
    expect(onDrop).not.toHaveBeenCalled();
  });

  it("gives the drag up on a second press, which reaches nothing else", () => {
    const { result, onDrop } = setup(["t1", "t2"]);
    const pressed = vi.fn();
    const clicked = vi.fn();
    document.body.addEventListener("mousedown", pressed);
    document.body.addEventListener("click", clicked);

    drag(result, "t1", "p2");
    act(() => { document.body.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, buttons: 1 })); });
    mouse("mouseup", 50);
    document.body.click();

    expect(result.current.dragSourceId).toBeNull();
    expect(pressed).not.toHaveBeenCalled();
    expect(clicked).not.toHaveBeenCalled();
    expect(onDrop).not.toHaveBeenCalled();
    document.body.removeEventListener("mousedown", pressed);
    document.body.removeEventListener("click", clicked);
  });

  it("keeps dragging when the middle button is released", () => {
    const { result, onDrop } = setup();

    drag(result, "t1", "p2");
    mouse("mouseup", 50, { button: 1, buttons: 1 });

    expect(result.current.dragSourceId).toBe("t1");
    expect(onDrop).not.toHaveBeenCalled();
  });

  it.each([
    ["Escape", () => window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }))],
    ["the window losing focus", () => window.dispatchEvent(new Event("blur"))],
  ])("is cancelled by %s", (_name, cancel) => {
    const { result, onDrop } = setup();

    drag(result, "t1", "p2");
    act(() => { cancel(); });
    mouse("mouseup", 50);

    expect(result.current.dragSourceId).toBeNull();
    expect(onDrop).not.toHaveBeenCalled();
  });

  it.each(["selectstart", "dragstart"])("refuses the browser's own %s during a press on a node", (type) => {
    const { result } = setup();
    const fire = () => {
      const event = new Event(type, { bubbles: true, cancelable: true });
      document.body.dispatchEvent(event);
      return event.defaultPrevented;
    };

    expect(fire()).toBe(false);
    act(() => { result.current.onDragStart("t1", 0, 0); });
    expect(fire()).toBe(true);
    mouse("mouseup", 0);
    expect(fire()).toBe(false);
  });
});
