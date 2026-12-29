import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, renderHook } from "@testing-library/react";
import type { ReactNode } from "react";
import { createPanel, PanelContext } from "@/stores/panel-context";
import { PANEL_REFRESH_MS, useViewedBoard } from "@/hooks/use-viewed-board";
import { useBoardStore, type SharedBoard } from "@/stores/use-board-store";
import { useTabCanvasStore } from "@/stores/use-tab-canvas-store";
import { useDrawnNode } from "@/hooks/use-drawn-node";
import type { MindmapNode } from "@/utils/tree-layout";

/** A held board; only its identity is read here. */
const board = (now: string): SharedBoard => Object.assign(Object.create(null), { now });

const publish = (next: SharedBoard) => act(() => { useBoardStore.setState({ viewed: next, viewedIn: "now" }); });

const panel = createPanel("other", null, false);

const beside = ({ children }: { children: ReactNode }) => (
  <PanelContext.Provider value={panel}>{children}</PanelContext.Provider>
);

beforeEach(() => {
  vi.useFakeTimers();
  useBoardStore.setState({ viewed: board("first"), viewedIn: "now" });
  useTabCanvasStore.setState({ moving: false });
});

afterEach(() => vi.useRealTimers());

describe("the board a view beside the one in use reads", () => {
  it("takes no change while changes keep coming, then the latest once the board is quiet", () => {
    let renders = 0;
    const { result } = renderHook(() => { renders += 1; return useViewedBoard(); }, { wrapper: beside });
    const before = renders;
    publish(board("second"));
    act(() => { vi.advanceTimersByTime(PANEL_REFRESH_MS - 1); });
    publish(board("third"));
    act(() => { vi.advanceTimersByTime(PANEL_REFRESH_MS - 1); });
    expect(renders).toBe(before);
    expect(result.current?.now).toBe("first");
    act(() => { vi.advanceTimersByTime(1); });
    expect(result.current?.now).toBe("third");
  });

  it("takes the latest as soon as the canvas starts to move", () => {
    const { result } = renderHook(() => useViewedBoard(), { wrapper: beside });
    publish(board("second"));
    act(() => { useTabCanvasStore.getState().setMoving(true); });
    expect(result.current?.now).toBe("second");
  });

  it("does not render for a canvas that moves with nothing to take in", () => {
    let renders = 0;
    renderHook(() => { renders += 1; return useViewedBoard(); }, { wrapper: beside });
    const before = renders;
    act(() => { useTabCanvasStore.getState().setMoving(true); });
    act(() => { useTabCanvasStore.getState().setMoving(false); });
    expect(renders).toBe(before);
  });

  it("follows every change in the view in use", () => {
    const { result } = renderHook(() => useViewedBoard());
    publish(board("second"));
    expect(result.current?.now).toBe("second");
  });
});

describe("a card in a view beside the one in use", () => {
  /** A board whose one Task row is a new object each time, as a reload makes it. */
  const reloaded = (): SharedBoard => Object.assign(Object.create(null), { load: { tasks: [{ id: "row" }] } });
  const node: MindmapNode = Object.assign(Object.create(null), { id: "task-row", rowId: "row", kind: "task", title: "as the tree says" });

  it("does not render for the rows of a board change, and draws what its tree says", () => {
    useBoardStore.setState({ board: reloaded() });
    let renders = 0;
    const { result } = renderHook(() => { renders += 1; return useDrawnNode(node); }, { wrapper: beside });
    const before = renders;
    act(() => { useBoardStore.setState({ board: reloaded() }); });
    expect(renders).toBe(before);
    expect(result.current).toBe(node);
  });
});
