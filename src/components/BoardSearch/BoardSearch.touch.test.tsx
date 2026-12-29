import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import BoardSearch from "./BoardSearch";
import { stepTaskStatus } from "@/api/node-gestures";
import { useMindmapStore } from "@/stores/use-mindmap-store";
import { fixtureRowId } from "@/test/node-fixture";
import { storedRowId } from "@/test/stored-id";
import { fingerDown, fingerTo, stubTouchOnly, swipe } from "@/test/touch";
import { ordinary } from "@/utils/status-mapping";
import type { MindmapNode } from "@/utils/tree-layout";

vi.mock("@/api/node-gestures", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/api/node-gestures")>()),
  stepTaskStatus: vi.fn(() => new Promise(() => undefined)),
}));
vi.mock("@/api/domains", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/api/domains")>()),
  listDomains: vi.fn(() => Promise.resolve([])),
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve([])) }));

function node(id: string, extra: Partial<MindmapNode>): MindmapNode {
  return { id, ...fixtureRowId(id), kind: "task", title: id, position: 0, tagIds: [], children: [], ...extra };
}

function tree(task: Partial<MindmapNode> = {}): MindmapNode {
  return node(`domain-${storedRowId(99)}`, {
    kind: "domain",
    children: [node(`aspect-${storedRowId(1)}`, {
      kind: "aspect", title: "Growth",
      children: [node(`task-${storedRowId(5)}`, { title: "Write mock", status: "todo", taskStatus: ordinary("todo"), ...task })],
    })],
  });
}

function open(board: MindmapNode, query: string) {
  render(<BoardSearch tree={board} allTasksAndGoals={[]} settle={() => Promise.resolve()} onSelect={vi.fn()} />);
  act(() => { useMindmapStore.getState().openSearch(); });
  fireEvent.change(screen.getByRole("textbox"), { target: { value: query } });
}

const row = (title: string) => {
  const found = screen.getByText(title).closest("[data-result-id]");
  if (!(found instanceof HTMLElement)) throw new Error("no touch row");
  return found;
};
const toast = () => useMindmapStore.getState().pendingToast?.message;
const under = () => document.querySelector("[data-swipe-under]");
const halfSwipe = (element: Element) => { fingerDown(element); fingerTo(element, [140, 100]); };

beforeEach(() => {
  vi.clearAllMocks();
  stubTouchOnly();
  useMindmapStore.setState({ pendingToast: null, searchOpen: false });
});
afterEach(() => { vi.unstubAllGlobals(); });

describe("swiping a result that cannot be stepped", () => {
  it("shows Blocked under a blocked Task, then refuses with the reason", () => {
    open(tree({ blockReasons: ["plumber"] }), "write");
    halfSwipe(row("Write mock"));
    expect(under()).toHaveTextContent("searchSwipeBlocked");
    swipe(row("Write mock"), 80);
    expect(toast()).toBe("stepsView:refusedBlocked");
    expect(stepTaskStatus).not.toHaveBeenCalled();
  });

  it("shows nothing under a kind with no status, then says so", () => {
    open(tree(), "growth");
    halfSwipe(row("Growth"));
    expect(under()).toBeEmptyDOMElement();
    swipe(row("Growth"), 80);
    expect(toast()).toBe("warnings:searchNothingToCycle");
  });

  it("shows nothing under a Compound Task", () => {
    open(tree({ compound: true }), "write");
    halfSwipe(row("Write mock"));
    expect(under()).toBeEmptyDOMElement();
  });

  it("says so when a held kind has no editor", () => {
    vi.useFakeTimers();
    open(tree(), "growth");
    fingerDown(row("Growth"));
    act(() => { vi.advanceTimersByTime(500); });
    fireEvent.touchEnd(row("Growth"), { touches: [], changedTouches: [{ target: row("Growth"), clientX: 100, clientY: 100 }] });
    expect(toast()).toBe("refusedNoEditor");
    vi.useRealTimers();
  });

  it("steps a Task as Alt+Enter does, keeping the search open", () => {
    open(tree(), "write");
    swipe(row("Write mock"), 80);
    expect(vi.mocked(stepTaskStatus).mock.calls.map(([, step]) => step)).toEqual(["advance"]);
    expect(screen.getByRole("textbox")).toHaveValue("write");
  });
});
