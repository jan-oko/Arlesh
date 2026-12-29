import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import NodeSearchModal from "./NodeSearchModal";
import { fingerDown, fingerTo, fingerUp, holdStill, stubTouchOnly, swipe } from "@/test/touch";
import { ordinary } from "@/utils/status-mapping";
import type { SearchableNode } from "@/utils/mindmap-tree";
import type { MindmapNode } from "@/utils/tree-layout";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key, i18n: { dir: () => "ltr" } }),
}));

const NODES: SearchableNode[] = [
  { id: "task-1", title: "Water the tomatoes", kind: "task", path: [] },
  { id: "task-2", title: "Water the lawn", kind: "task", path: [] },
];

const board: ReadonlyMap<string, MindmapNode> = new Map(NODES.map((n): [string, MindmapNode] => [n.id, {
  id: n.id, kind: n.kind, title: n.title, status: "todo", taskStatus: ordinary("todo"), position: 0, tagIds: [], children: [],
}]));

function open(nodes: SearchableNode[] = NODES) {
  const handlers = { onSelect: vi.fn(), onClose: vi.fn(), onCycle: vi.fn(), onEdit: vi.fn(), onShowCard: vi.fn() };
  const element = (offered: SearchableNode[]) => <NodeSearchModal nodes={offered} nodeOf={(id) => board.get(id)} {...handlers} />;
  const view = render(element(nodes));
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "water" } });
  return { ...handlers, rerender: (offered: SearchableNode[]) => view.rerender(element(offered)) };
}

const row = (title = "Water the tomatoes") => {
  const found = screen.getByText(title).closest("[data-result-id]");
  if (!(found instanceof HTMLElement)) throw new Error("no touch row");
  return found;
};
const under = () => document.querySelector("[data-swipe-under]");

function expectNothingDone(handlers: ReturnType<typeof open>) {
  for (const handler of [handlers.onSelect, handlers.onCycle, handlers.onEdit, handlers.onShowCard]) {
    expect(handler).not.toHaveBeenCalled();
  }
}

beforeEach(() => { vi.useFakeTimers(); stubTouchOnly(); });
afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); document.documentElement.dir = ""; });

describe.each(["ltr", "rtl"])("the node search under a finger (%s)", (direction) => {
  beforeEach(() => { document.documentElement.dir = direction; });

  it("goes to a result on a tap", () => {
    const handlers = open();
    swipe(row(), 0);
    expect(handlers.onSelect).toHaveBeenCalledWith("task-1");
    expect(handlers.onEdit).not.toHaveBeenCalled();
  });

  it("steps the status on a swipe right past 60 px, and does not go to it", () => {
    const handlers = open();
    swipe(row("Water the lawn"), 61);
    expect(handlers.onCycle).toHaveBeenCalledWith("task-2");
    expect(handlers.onSelect).not.toHaveBeenCalled();
    expect(handlers.onShowCard).not.toHaveBeenCalled();
    expect(handlers.onClose).not.toHaveBeenCalled();
  });

  it("shows the card on a swipe left past 60 px, and does not go to it", () => {
    const handlers = open();
    swipe(row(), -61);
    expect(handlers.onShowCard).toHaveBeenCalledWith("task-1");
    expect(handlers.onSelect).not.toHaveBeenCalled();
    expect(handlers.onCycle).not.toHaveBeenCalled();
  });

  it.each([59, -59, 20])("slides back from %i px, doing nothing", (dx) => {
    const handlers = open();
    swipe(row(), dx);
    expectNothingDone(handlers);
    expect(row().style.transform).toBe("");
    expect(under()).toBeNull();
  });

  it("follows the finger, showing the next status under a swipe right and the card under a left one", () => {
    open();
    fingerDown(row());
    fingerTo(row(), [140, 102]);
    expect(row().style.transform).toBe("translateX(40px)");
    expect(under()).toHaveAttribute("data-swipe-under", "step");
    expect(under()).toHaveTextContent("task.in_progress");
    expect(under()?.querySelector("svg")).not.toBeNull();
    fingerTo(row(), [50, 102]);
    expect(row().style.transform).toBe("translateX(-50px)");
    expect(under()).toHaveTextContent("searchSwipeShowCard");
  });

  it("does nothing when a swipe comes back to where it began", () => {
    const handlers = open();
    fingerDown(row());
    fingerTo(row(), [180, 100]);
    fingerTo(row(), [101, 100]);
    fingerUp(row(), [101, 100]);
    expectNothingDone(handlers);
  });

  it("leaves a vertical move to scrolling, even one that wanders sideways afterwards", () => {
    const handlers = open();
    fingerDown(row());
    fingerTo(row(), [104, 140]);
    fingerTo(row(), [220, 150]);
    expect(row().style.transform).toBe("");
    holdStill();
    fingerUp(row(), [220, 150]);
    expectNothingDone(handlers);
  });

  it("opens the editor when a held finger lifts, not before, and does not also go to it", () => {
    const handlers = open();
    fingerDown(row());
    holdStill();
    expect(handlers.onEdit).not.toHaveBeenCalled();
    fingerUp(row());
    expect(handlers.onEdit).toHaveBeenCalledWith("task-1");
    expect(handlers.onSelect).not.toHaveBeenCalled();
  });

  it("keeps a held row in place when the finger then moves sideways, and still edits on the lift", () => {
    const handlers = open();
    fingerDown(row());
    holdStill();
    fingerTo(row(), [190, 100]);
    expect(row().style.transform).toBe("");
    fingerUp(row(), [190, 100]);
    expect(handlers.onEdit).toHaveBeenCalledWith("task-1");
    expect(handlers.onCycle).not.toHaveBeenCalled();
  });

  it("lets a hold go when the finger then scrolls", () => {
    const handlers = open();
    fingerDown(row());
    holdStill();
    fingerTo(row(), [100, 150]);
    fingerUp(row(), [100, 150]);
    expectNothingDone(handlers);
  });
});

describe("the node search under a finger", () => {
  it("keeps a stepped row where it was when its new status takes it out of the results", () => {
    const handlers = open();
    swipe(row("Water the lawn"), 80);
    handlers.rerender(NODES.slice(0, 1));
    expect(row("Water the lawn")).toBeInTheDocument();
  });

  it("puts the row back when the touch is cancelled", () => {
    const handlers = open();
    fingerDown(row());
    fingerTo(row(), [190, 100]);
    fireEvent.touchCancel(row());
    expect(row().style.transform).toBe("");
    expectNothingDone(handlers);
  });

  it("keeps the query through a gesture", () => {
    open();
    swipe(row(), -90);
    expect(screen.getByRole("textbox")).toHaveValue("water");
  });

  it("marks itself so the view behind leaves its touches alone", () => {
    open();
    expect(row().closest("[data-gesture-skip]")).not.toBeNull();
  });
});

describe("the desktop's node search", () => {
  it("has no touch rows: a row commits on mouse down and no finger swipes it", () => {
    vi.unstubAllGlobals();
    const handlers = open();
    const item = screen.getAllByRole("listitem")[0];
    if (item === undefined) throw new Error("no row");
    expect(document.querySelector("[data-result-id]")).toBeNull();
    expect(document.querySelector("[data-touch-sheet]")).toBeNull();
    swipe(item, 90);
    expect(handlers.onCycle).not.toHaveBeenCalled();
    fireEvent.mouseDown(item);
    expect(handlers.onSelect).toHaveBeenCalledWith("task-1");
  });
});
