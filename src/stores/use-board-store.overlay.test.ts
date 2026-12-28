import { describe, it, expect, vi, beforeEach } from "vitest";
import { waitFor } from "@testing-library/react";
import type { BoardChange, BoardItem } from "@/api/board";
import { loadMindmap } from "@/api/mindmap";
import type { MindmapLoad } from "@/api/mindmap";
import type { Task } from "@/api/tasks";
import { useBoardStore } from "@/stores/use-board-store";
import { indexBoard } from "@/utils/board-changes";
import { currentBoard } from "@/test/current-board";
import { storedRowId } from "@/test/stored-id";

const changes = new Set<(change: BoardChange | null) => void>();
const items = new Set<(item: BoardItem) => void>();

vi.mock("@/api/board", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/api/board")>()),
  onBoardChanged: vi.fn((handler: (change: BoardChange | null) => void) => {
    changes.add(handler);
    return Promise.resolve(() => { changes.delete(handler); });
  }),
  onBoardItem: vi.fn((handler: (item: BoardItem) => void) => {
    items.add(handler);
    return Promise.resolve(() => { items.delete(handler); });
  }),
}));

vi.mock("@/api/mindmap", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/api/mindmap")>()),
  loadMindmap: vi.fn(),
}));

const EPOCH = "run1";
const TASK = storedRowId(1);

const task = (title: string, status: "todo" | "in_progress" | "done"): Task => ({
  id: TASK, title, parent_type: "goal", parent_id: storedRowId(2),
  status: { kind: "ordinary", status }, delegate_to: null, agentic: null, asynchronous: false,
  time_scope: null, on_scope_exit: null, plan: null, archival: "live", tag_ids: [], position: 0, is_private: false,
});

const board = (status: "todo" | "in_progress" | "done"): MindmapLoad => ({
  domains: [], goals: [], tasks: [task("Write code", status)], commitments: [], expectations: [], infos: [],
  flows: [], flow_goals: [], flow_tasks: [], flow_commitments: [], flow_expectations: [], flow_cycles: [],
  flow_dependencies: [], block_reasons: [], task_dependencies: [], flow_instance_nodes: [], lifecycles: [], habits: [],
});

const item = (revision: number, status: string): BoardItem => ({
  epoch: EPOCH, revision, items: [{ id: TASK, fields: { status: { kind: "ordinary", status } } }],
});

/** The publication `seq` at `revision`, holding the Task at `status`. */
const publication = (seq: number, revision: number, status: "todo" | "in_progress" | "done"): BoardChange => ({
  epoch: EPOCH, seq, revision, now: "2026-12-28T12:00:00", hash: indexBoard(board(status)).digests.total,
  changes: { tasks: { set: [[`task-${TASK}`, task("Write code", status)]], del: [] } },
});

const shown = (): unknown => useBoardStore.getState().board?.load.tasks[0]?.status;
const emitItem = (value: BoardItem): void => items.forEach((listener) => listener(value));
const emitChange = (value: BoardChange): void => changes.forEach((listener) => listener(value));

describe("the node a press touched, before the board is derived", () => {
  let release: () => void = () => {};

  beforeEach(async () => {
    release();
    vi.mocked(loadMindmap).mockResolvedValue(currentBoard(board("todo"), { epoch: EPOCH, seq: 1, revision: 1 }));
    release = useBoardStore.getState().acquire();
    await waitFor(() => expect(useBoardStore.getState().board).not.toBeNull());
  });

  it("is painted at once, outside the board's digests and stamp", () => {
    const before = useBoardStore.getState().board;

    emitItem(item(2, "in_progress"));

    expect(shown()).toEqual({ kind: "ordinary", status: "in_progress" });
    expect(useBoardStore.getState().board?.digests).toBe(before?.digests);
    expect(useBoardStore.getState().board?.stamp).toBe(before?.stamp);
  });

  it("never goes back to an older value over quick presses", () => {
    emitItem(item(2, "in_progress"));
    emitItem(item(3, "done"));

    emitChange(publication(2, 2, "in_progress"));

    expect(shown()).toEqual({ kind: "ordinary", status: "done" });
  });

  it("goes away when a publication holds its write, a refusal's rollback included", () => {
    emitItem(item(2, "in_progress"));

    emitChange(publication(2, 3, "todo"));

    expect(shown()).toEqual({ kind: "ordinary", status: "todo" });
  });

  it("is ignored when the board already holds the write", () => {
    emitChange(publication(2, 2, "done"));

    emitItem(item(2, "in_progress"));

    expect(shown()).toEqual({ kind: "ordinary", status: "done" });
  });
});
