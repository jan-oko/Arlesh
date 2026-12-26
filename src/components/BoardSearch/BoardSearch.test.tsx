import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import BoardSearch from "./BoardSearch";
import { stepTaskStatus, toggleTaskAgentic } from "@/api/node-gestures";
import { updateTask } from "@/api/tasks";
import { redo, undo } from "@/api/gesture";
import { useMindmapStore } from "@/stores/use-mindmap-store";
import { useInputCaptureStore } from "@/stores/use-input-capture-store";
import { usePendingWritesStore } from "@/stores/use-pending-writes-store";
import { fixtureRowId } from "@/test/node-fixture";
import { patchedFields } from "@/test/lane-helpers";
import { storedRowId } from "@/test/stored-id";
import { ordinary } from "@/utils/status-mapping";
import type { MindmapNode } from "@/utils/tree-layout";

vi.mock("@/api/node-gestures", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/api/node-gestures")>()),
  stepTaskStatus: vi.fn(),
  pressCommitmentVerdict: vi.fn(() => new Promise(() => undefined)),
  toggleTaskAgentic: vi.fn(() => new Promise(() => undefined)),
}));
vi.mock("@/api/domains", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/api/domains")>()),
  listDomains: vi.fn(() => Promise.resolve([])),
}));
vi.mock("@/api/tasks", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/api/tasks")>()),
  updateTask: vi.fn(),
}));

vi.mock("@/api/gesture", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/api/gesture")>()),
  undo: vi.fn(() => Promise.resolve(null)),
  redo: vi.fn(() => Promise.resolve(null)),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve([])) }));

const TASK = `task-${storedRowId(5)}`;
const ASPECT = `aspect-${storedRowId(1)}`;
const PROJECT = `project-${storedRowId(2)}`;
const COMMITMENT = `commitment-${storedRowId(7)}`;

function node(id: string, extra: Partial<MindmapNode>): MindmapNode {
  return { id, ...fixtureRowId(id), kind: "task", title: id, position: 0, tagIds: [], children: [], ...extra };
}

function board(task: Partial<MindmapNode> = {}): MindmapNode {
  return node(`domain-${storedRowId(99)}`, {
    kind: "domain",
    children: [node(ASPECT, {
      kind: "aspect", title: "Growth",
      children: [node(PROJECT, {
        kind: "project", title: "Arlesh project", status: "active",
        children: [
          node(TASK, { title: "Write mock", status: "todo", taskStatus: ordinary("todo"), ...task }),
          node(COMMITMENT, { kind: "commitment", title: "Walk daily", verdict: "unresolved" }),
        ],
      })],
    })],
  });
}

function element(tree: MindmapNode) {
  return <BoardSearch tree={tree} allTasksAndGoals={[]} settle={() => Promise.resolve()} onSelect={vi.fn()} />;
}

const box = () => screen.getByPlaceholderText("common:searchNodesPlaceholder");
const type = (query: string) => fireEvent.change(box(), { target: { value: query } });
const altEnter = () => fireEvent.keyDown(box(), { key: "Enter", code: "Enter", altKey: true });
const altE = () => fireEvent.keyDown(box(), { code: "KeyE", key: "e", altKey: true });
const altS = () => fireEvent.keyDown(box(), { code: "KeyS", key: "s", altKey: true });
const toast = () => useMindmapStore.getState().pendingToast?.message;
const card = () => screen.queryByRole("dialog", { name: "nodeCardLabel" });
const press = (code: string, modifiers: Partial<Record<"altKey" | "ctrlKey" | "shiftKey", boolean>> = {}) =>
  fireEvent.keyDown(card() as HTMLElement, { code, key: code, ...modifiers });

function open(tree: MindmapNode, query: string) {
  const view = render(element(tree));
  act(() => { useMindmapStore.getState().openSearch(); });
  type(query);
  return view;
}

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(stepTaskStatus).mockReturnValue(new Promise(() => undefined));
  vi.mocked(updateTask).mockReturnValue(new Promise(() => undefined));
  usePendingWritesStore.getState().reset();
  usePendingWritesStore.getState().reportBoard({ read: 0, epoch: null, seq: null, revision: null, at: 0 });
  useMindmapStore.setState({ pendingToast: null, searchOpen: false });
});

describe("Alt+Enter in the node search", () => {
  it("cycles the Task as Enter does, keeps the search open, and shows its card once it has changed", () => {
    const view = open(board(), "write");
    altEnter();
    expect(patchedFields()).toEqual([{ status: "in_progress", taskStatus: ordinary("in_progress") }]);
    expect(updateTask).not.toHaveBeenCalled();
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    view.rerender(element(board({ status: "in_progress", taskStatus: ordinary("in_progress") })));
    expect(within(screen.getByRole("status")).getByText("Write mock")).toBeInTheDocument();
    expect(box()).toHaveValue("write");
  });

  it("drops the card toast after a couple of seconds", () => {
    vi.useFakeTimers();
    const view = open(board(), "write");
    altEnter();
    view.rerender(element(board({ status: "in_progress", taskStatus: ordinary("in_progress") })));
    act(() => { vi.advanceTimersByTime(2500); });
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    vi.useRealTimers();
  });

  it.each([
    ["a blocked Task", { blockReasons: ["x"] }, "stepsView:refusedBlocked"],
    ["a Compound Task", { compound: true }, "warnings:compoundStatusRefused"],
  ])("refuses %s with a toast, writing nothing and showing no card", (_name, extra, message) => {
    open(board(extra), "write");
    altEnter();
    expect(toast()).toBe(message);
    expect(patchedFields()).toEqual([]);
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });

  it("cycles a Commitment's verdict", () => {
    open(board(), "walk");
    altEnter();
    expect(patchedFields()).toEqual([{ verdict: "kept" }]);
  });

  it("says so on a kind Enter does nothing to", () => {
    open(board(), "arlesh project");
    altEnter();
    expect(toast()).toBe("warnings:searchNothingToCycle");
    expect(patchedFields()).toEqual([]);
  });
});

describe("Alt+E in the node search", () => {
  it("opens the node's editor over the search, and Escape returns to the same query", () => {
    open(board(), "write");
    altE();
    expect(useMindmapStore.getState().searchOpen).toBe(true);
    const title = screen.getByDisplayValue("Write mock");
    expect(box()).not.toHaveFocus();
    fireEvent.keyDown(title, { key: "Escape", code: "Escape" });
    expect(screen.queryByDisplayValue("Write mock")).not.toBeInTheDocument();
    expect(box()).toHaveValue("write");
    expect(box()).toHaveFocus();
    expect(useMindmapStore.getState().searchOpen).toBe(true);
  });

  it("refuses an Aspect, which has no editor, and keeps the search open", () => {
    open(board(), "growth");
    altE();
    expect(toast()).toBe("refusedNoEditor");
    expect(useMindmapStore.getState().searchOpen).toBe(true);
  });
});

describe("Alt+S in the node search", () => {
  it("shows the Task as a card with its path, and Escape returns to the search", () => {
    open(board(), "write");
    altS();
    const dialog = card();
    expect(dialog).toBeInTheDocument();
    expect(within(dialog as HTMLElement).getByText("Arlesh project")).toBeInTheDocument();
    fireEvent.keyDown(dialog as HTMLElement, { key: "Escape" });
    expect(card()).not.toBeInTheDocument();
    expect(box()).toHaveValue("write");
    expect(box()).toHaveFocus();
    expect(useMindmapStore.getState().searchOpen).toBe(true);
  });

  it("returns to the search on a click outside the card", () => {
    open(board(), "write");
    altS();
    fireEvent.click(document.querySelector("[data-card-overlay]") as Element);
    expect(card()).not.toBeInTheDocument();
    expect(useMindmapStore.getState().searchOpen).toBe(true);
  });

  it("steps the status from the card's glyph, and follows the board", () => {
    const view = open(board(), "write");
    altS();
    fireEvent.click(within(card() as HTMLElement).getByRole("button", { name: "listView:cycleStatus" }));
    expect(patchedFields()).toEqual([{ status: "in_progress", taskStatus: ordinary("in_progress") }]);
    view.rerender(element(board({ title: "Renamed", status: "todo", taskStatus: ordinary("todo") })));
    expect(within(card() as HTMLElement).getByText("Renamed")).toBeInTheDocument();
  });

  it("opens the editor on E, over the card", () => {
    open(board(), "write");
    altS();
    press("KeyE");
    expect(screen.getByDisplayValue("Write mock")).toBeInTheDocument();
    expect(card()).toBeInTheDocument();
  });

  it.each([
    ["Commitment", "walk", "listView:cycleVerdict"],
    ["Project", "arlesh project", "stepsView:openEditor"],
  ])("shows a %s as a card", (_kind, query, control) => {
    open(board(), query);
    altS();
    expect(within(card() as HTMLElement).getByRole("button", { name: control })).toBeInTheDocument();
  });

  it("returns from the editor to the card, and only the editor takes keys meanwhile", () => {
    open(board(), "write");
    altS();
    press("KeyE");
    press("Enter");
    expect(patchedFields()).toEqual([]);
    fireEvent.keyDown(screen.getByDisplayValue("Write mock"), { key: "Escape", code: "Escape" });
    expect(screen.queryByDisplayValue("Write mock")).not.toBeInTheDocument();
    expect(card()).toHaveFocus();
  });

  it("cycles the Task on Enter, without a card toast", () => {
    const view = open(board(), "write");
    altEnter();
    altS();
    usePendingWritesStore.getState().reset();
    press("Enter");
    view.rerender(element(board({ status: "in_progress", taskStatus: ordinary("in_progress") })));
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    expect(card()).toBeInTheDocument();
  });

  it.each([
    ["Enter", "Enter", {}, "write", [{ status: "in_progress", taskStatus: ordinary("in_progress") }]],
    ["Alt+Enter", "Enter", { altKey: true }, "write", [{ status: "started", taskStatus: ordinary("started") }]],
    ["Enter on a Commitment", "Enter", {}, "walk", [{ verdict: "kept" }]],
    ["X", "KeyX", {}, "walk", [{ verdict: "broken" }]],
  ])("takes %s as the views do", (_name, code, modifiers, query, written) => {
    open(board(), query);
    altS();
    press(code, modifiers);
    expect(patchedFields()).toEqual(written);
  });

  it.each([
    ["Enter", {}],
    ["Enter", { altKey: true }],
  ])("refuses %s %o on a blocked Task with a toast", (code, modifiers) => {
    open(board({ blockReasons: ["x"] }), "write");
    altS();
    press(code, modifiers);
    expect(toast()).toBe("stepsView:refusedBlocked");
    expect(patchedFields()).toEqual([]);
  });

  it("says there is nothing to step on a Project", () => {
    open(board(), "arlesh project");
    altS();
    press("Enter");
    expect(toast()).toBe("warnings:searchNothingToCycle");
  });

  it.each([
    ["B", "KeyB"],
    ["A", "KeyA"],
    ["W", "KeyW"],
    ["V", "KeyV"],
  ])("writes the Task's flag on %s", async (_name, code) => {
    open(board(), "write");
    altS();
    await act(async () => { press(code); });
    expect(vi.mocked(updateTask).mock.calls.length + vi.mocked(toggleTaskAgentic).mock.calls.length).toBe(1);
  });

  it("opens the Plan picker on P, which takes the keys and gives them back on Escape", () => {
    open(board(), "write");
    altS();
    press("KeyP");
    const picker = screen.getByRole("dialog", { name: "quickPlanPicker" });
    press("Enter");
    expect(patchedFields()).toEqual([]);
    fireEvent.keyDown(picker, { key: "Escape", code: "Escape" });
    expect(screen.queryByRole("dialog", { name: "quickPlanPicker" })).not.toBeInTheDocument();
    expect(card()).toHaveFocus();
  });

  it("opens the dependency picker on D", () => {
    open(board(), "write");
    altS();
    press("KeyD");
    expect(screen.getByRole("combobox")).toBeInTheDocument();
  });

  it("opens the editor at the wait on Shift+W", () => {
    open(board(), "write");
    altS();
    press("KeyW", { shiftKey: true });
    expect(screen.getByDisplayValue("Write mock")).toBeInTheDocument();
  });

  it("undoes on Ctrl+Z and redoes on Ctrl+Shift+Z", async () => {
    open(board(), "write");
    altS();
    await act(async () => { press("KeyZ", { ctrlKey: true }); });
    expect(undo).toHaveBeenCalled();
    await act(async () => { press("KeyZ", { ctrlKey: true, shiftKey: true }); });
    expect(redo).toHaveBeenCalled();
  });

  it.each(["Tab", "Delete"])("leaves %s alone", (code) => {
    open(board(), "write");
    altS();
    press(code);
    expect(patchedFields()).toEqual([]);
    expect(card()).toBeInTheDocument();
  });

  it("holds the keyboard while the card is up", () => {
    open(board(), "write");
    altS();
    expect(useInputCaptureStore.getState().captors.size).toBe(2);
  });
});
