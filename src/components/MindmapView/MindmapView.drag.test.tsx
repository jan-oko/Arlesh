import { describe, it, expect, vi, beforeEach } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { render, act } from "@testing-library/react";
import MindmapView from "./MindmapView";
import { useMindmapData } from "./use-mindmap-data";
import { useFilterStore } from "@/stores/use-filter-store";
import { useTabsStore } from "@/stores/use-tabs-store";
import type { MindmapNode, NodeKind } from "@/utils/tree-layout";
import { storedRowId } from "@/test/stored-id";
import { mockGestureProtocol } from "@/test/command-mock";
import { ALL_FILTER } from "@/test/all-filter";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("./use-mindmap-data");
vi.mock("./use-node-editor", () => ({
  useNodeEditor: () => ({
    editorModal: null, setEditorModal: vi.fn(), allTags: [], domainNames: new Map(),
    availableForDep: [], onDoubleClick: vi.fn(), confirmScopeClamp: vi.fn(),
  }),
}));
vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string) => key }) }));

const centerOnRoot = vi.fn();
const panBy = vi.fn();
/** Where the canvas is: off everything until something centres it, as the real one would move. */
const viewport = { x: -100000, y: -100000, scale: 1, width: 800, height: 600 };
const centerOnPoint = vi.fn((x: number, y: number) => {
  viewport.x = viewport.width / 2 - x;
  viewport.y = viewport.height / 2 - y;
});

/** A canvas that starts with nothing on screen, which is when the view recentres itself. */
vi.mock("@/components/MindmapCanvas/MindmapCanvas", async () => {
  const { forwardRef, useImperativeHandle } = await import("react");
  return {
    default: forwardRef((
      { onDragStart, onCanvasClick }: { onDragStart: (id: string, x: number, y: number) => void; onCanvasClick: () => void },
      ref,
    ) => {
      useImperativeHandle(ref, () => ({
        centerOnRoot, panBy, centerOnPoint, userMoves: () => 0, ensureVisible: vi.fn(), zoomIn: vi.fn(), zoomOut: vi.fn(),
        getViewport: () => viewport,
      }));
      return (
        <div data-testid="canvas" onClick={onCanvasClick} onMouseDown={(e) => onDragStart(TASK, e.clientX, e.clientY)} />
      );
    }),
  };
});

function node(kind: NodeKind, n: number, children: MindmapNode[] = []): MindmapNode {
  return { id: `${kind}-${storedRowId(n)}`, rowId: storedRowId(n), kind, title: `${kind} ${n}`, position: n, tagIds: [], children };
}

const TASK = `task-${storedRowId(3)}`;
const TARGET = `project-${storedRowId(4)}`;
const TREE: MindmapNode = {
  id: "root", kind: "domain", title: "Root", position: 0, tagIds: [],
  children: [node("aspect", 1, [node("project", 2, [node("task", 3)]), node("project", 4)])],
};

function mindmapStore() {
  const store = useTabsStore.getState().tabs[0]?.stores.mindmap;
  if (store === undefined) throw new Error("no active tab");
  return store;
}

beforeEach(() => {
  Object.assign(viewport, { x: -100000, y: -100000 });
  mockGestureProtocol();
  vi.mocked(useMindmapData).mockReturnValue({
    tree: TREE, isLoading: false, error: null,
    loadCondition: { failedFlows: [], unrenderableCommitmentFlows: [] },
    settle: vi.fn(), moveNode: vi.fn(),
  } as unknown as ReturnType<typeof useMindmapData>);
  useFilterStore.setState({ filter: ALL_FILTER });
  mindmapStore().setState({ selectedNodeId: TASK, selectedNodeIds: new Set([TASK]), subtreeRootId: null });
  document.elementFromPoint = () => null;
});

describe("MindmapView while a node is dragged", () => {
  it("does not move the canvas, and Escape gives the drag up without losing the selection", () => {
    const view = render(<MindmapView />);
    const canvas = view.getByTestId("canvas");
    centerOnRoot.mockClear();
    const fire = (target: EventTarget, event: Event) => act(() => { target.dispatchEvent(event); });

    fire(canvas, new MouseEvent("mousedown", { bubbles: true, buttons: 1 }));
    fire(window, new MouseEvent("mousemove", { clientX: 50, buttons: 1 }));

    expect(view.queryByText("task 3")).not.toBeNull();
    expect(centerOnRoot).not.toHaveBeenCalled();

    fire(window, new KeyboardEvent("keydown", { key: "Escape", code: "Escape", bubbles: true }));
    fire(canvas, new MouseEvent("mouseup", { bubbles: true }));
    fire(canvas, new MouseEvent("click", { bubbles: true }));

    expect(view.queryByText("task 3")).toBeNull();
    expect([...mindmapStore().getState().selectedNodeIds]).toEqual([TASK]);
    expect(panBy).not.toHaveBeenCalled();
  });

  it("centres on the node a drop landed on, and does not recentre on the root for it", async () => {
    const view = render(<MindmapView />);
    const canvas = view.getByTestId("canvas");
    vi.mocked(invoke).mockImplementation((command) => Promise.resolve(
      command === "reparent_scope_conflicts" ? { ancestor_time_scope: null, conflicts: [] }
      : command === "open_gesture" ? "gesture-1" : [],
    ));
    centerOnRoot.mockClear();
    centerOnPoint.mockClear();
    document.elementFromPoint = () => {
      const over = document.createElement("div");
      over.setAttribute("data-node-id", TARGET);
      return over;
    };
    const fire = (target: EventTarget, event: Event) => act(() => { target.dispatchEvent(event); });

    fire(canvas, new MouseEvent("mousedown", { bubbles: true, buttons: 1 }));
    fire(window, new MouseEvent("mousemove", { clientX: 50, buttons: 1 }));
    await act(async () => { window.dispatchEvent(new MouseEvent("mouseup", { clientX: 50 })); });

    expect(centerOnPoint).toHaveBeenCalledTimes(1);
    expect(centerOnRoot).not.toHaveBeenCalled();
  });
});
