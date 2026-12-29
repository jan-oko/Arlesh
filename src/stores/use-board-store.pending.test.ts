import { describe, it, expect, vi, beforeEach } from "vitest";
import { waitFor } from "@testing-library/react";
import type { BoardChange, BoardItem, PendingNodes } from "@/api/board";
import { loadMindmap } from "@/api/mindmap";
import type { MindmapLoad } from "@/api/mindmap";
import type { Task } from "@/api/tasks";
import { useBoardStore } from "@/stores/use-board-store";
import { useClientModeStore } from "@/stores/use-client-mode-store";
import { indexBoard } from "@/utils/board-changes";
import { currentBoard } from "@/test/current-board";
import { storedRowId } from "@/test/stored-id";

const changes = new Set<(change: BoardChange | null) => void>();
const items = new Set<(item: BoardItem) => void>();
const tellings = new Set<(pending: PendingNodes) => void>();
/** What the backend answers when a window asks which nodes are unfinished. */
let asked: PendingNodes | null = null;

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
  onBoardPending: vi.fn((handler: (pending: PendingNodes) => void) => {
    tellings.add(handler);
    return Promise.resolve(() => { tellings.delete(handler); });
  }),
  boardPending: vi.fn(() => Promise.resolve(asked)),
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

const tell = (version: number, ...nodes: PendingNodes["nodes"]): void =>
  tellings.forEach((listener) => listener({ epoch: EPOCH, version, nodes }));
const marked = (): string[] => [...useBoardStore.getState().unfinished];
const emitItem = (value: BoardItem): void => items.forEach((listener) => listener(value));
const emitChange = (value: BoardChange): void => changes.forEach((listener) => listener(value));

describe("the nodes marked as unfinished", () => {
  let release: () => void = () => {};

  beforeEach(async () => {
    release();
    asked = null;
    useClientModeStore.setState({ status: { mode: "client", first_run: false, server: null, api_version: 1, standalone_available: false } });
    vi.mocked(loadMindmap).mockResolvedValue(currentBoard(board("todo"), { epoch: EPOCH, seq: 1, revision: 1 }));
    release = useBoardStore.getState().acquire();
    await waitFor(() => expect(useBoardStore.getState().board).not.toBeNull());
  });

  it("appear with the node's own new status and leave when the board holds the server's answer", () => {
    emitItem(item(2, "in_progress"));
    tell(1, { id: TASK });
    expect(marked()).toEqual([TASK]);

    emitChange(publication(2, 2, "in_progress"));
    expect(marked()).toEqual([TASK]);

    tell(2, { id: TASK, until: 3 });
    expect(marked()).toEqual([TASK]);
    emitChange(publication(3, 3, "done"));
    expect(marked()).toEqual([]);
  });

  it("leave at once when the server only confirmed what the board already holds", () => {
    tell(1, { id: TASK });
    emitChange(publication(2, 2, "in_progress"));

    tell(2, { id: TASK, until: 2 });

    expect(marked()).toEqual([]);
  });

  it("stay through two quick presses until the last is finished", () => {
    emitItem(item(2, "in_progress"));
    tell(1, { id: TASK });
    emitItem(item(3, "done"));

    emitChange(publication(2, 2, "in_progress"));
    expect(marked()).toEqual([TASK]);

    emitChange(publication(3, 3, "done"));
    expect(marked()).toEqual([TASK]);
    tell(2, { id: TASK, until: 3 });
    expect(marked()).toEqual([]);
  });

  it("leave with a refused change's rollback", () => {
    tell(1, { id: TASK });
    emitChange(publication(2, 2, "in_progress"));
    tell(2, { id: TASK, until: 3 });

    emitChange(publication(3, 3, "todo"));

    expect(marked()).toEqual([]);
  });

  it("are read again after a whole-board load, which may have missed the tellings", async () => {
    tell(1, { id: TASK });
    asked = { epoch: EPOCH, version: 2, nodes: [] };

    await useBoardStore.getState().load();

    await waitFor(() => expect(marked()).toEqual([]));
  });

  it("are dropped with a board of another run, as after a reconnect to another server", async () => {
    tell(1, { id: TASK });
    vi.mocked(loadMindmap).mockResolvedValue(currentBoard(board("todo"), { epoch: "run2", seq: 1, revision: 1 }));

    await useBoardStore.getState().load();

    expect(marked()).toEqual([]);
  });

  it("do not change the board the views read", () => {
    const before = useBoardStore.getState().board;

    tell(1, { id: TASK });

    expect(useBoardStore.getState().board).toBe(before);
  });
});
