import { describe, it, expect, vi, beforeEach } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { BoardChange, BoardItem } from "@/api/board";
import type { Commitment } from "@/api/commitments";
import { loadMindmap } from "@/api/mindmap";
import type { MindmapLoad } from "@/api/mindmap";
import type { ItemLifecycle } from "@/api/scope-lifecycle";
import type { Verdict } from "@/api/verdict";
import CardToast from "@/components/BoardSearch/CardToast";
import ZenJudgedCard from "@/components/ZenView/ZenJudgedCard";
import ZenStrip from "@/components/ZenView/ZenStrip";
import { treeOfBoard } from "@/components/MindmapView/use-mindmap-data";
import type { TreeInputs } from "@/components/MindmapView/use-mindmap-data";
import { currentNodeNow } from "@/hooks/use-drawn-node";
import { useBoardStore } from "@/stores/use-board-store";
import { expectationNodeId } from "@/utils/node-uuid";
import { currentBoard } from "@/test/current-board";
import { storedRowId } from "@/test/stored-id";
import type { MindmapNode } from "@/utils/tree-layout";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve([])) }));

const items = new Set<(item: BoardItem) => void>();

vi.mock("@/api/board", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/api/board")>()),
  onBoardChanged: vi.fn(() => Promise.resolve(() => {})),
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
const PROJECT = storedRowId(1);
const TASK = storedRowId(2);
const GOAL = storedRowId(3);
const PROMISE = storedRowId(4);
const WAIT = storedRowId(5);
const NEWCOMER = storedRowId(6);

const under = { parent_type: "project", parent_id: PROJECT };
const common = { tag_ids: [], position: 0, is_private: false, time_scope: null };

const promise = (verdict: Verdict): Commitment => ({ id: PROMISE, title: "Asleep by midnight", ...under, ...common, verdict });

/** The lifecycle of each row as the board serves it: a live one, the Commitment's verdict with it. */
const lifecycle = (node_type: string, node_id: typeof TASK, verdict?: Verdict): ItemLifecycle => ({
  node_type, node_id, timing: "active", archival: "live", archival_conflict: false,
  ...(verdict === undefined ? {} : { verdict }),
});

const board = (verdict: Verdict): MindmapLoad => ({
  domains: [{
    id: PROJECT, title: "Home", description: null, subtype: "aspect", parent_id: null, status: "active",
    knowledge_base_directory: null, color: null, position: 0, is_private: false,
  }],
  tasks: [{
    id: TASK, title: "Lights off", ...under, ...common, status: { kind: "ordinary", status: "todo" },
    delegate_to: null, agentic: null, asynchronous: false, on_scope_exit: null, plan: null, archival: "live",
  }],
  goals: [{ id: GOAL, title: "Rest", ...under, ...common, status: "active", on_scope_exit: null }],
  commitments: [promise(verdict)],
  expectations: [{ id: WAIT, title: "A reply", ...under, ...common, status: "pending", archival: "live" }],
  infos: [], flows: [], flow_goals: [], flow_tasks: [], flow_commitments: [], flow_expectations: [],
  flow_cycles: [], flow_dependencies: [], block_reasons: [], task_dependencies: [], flow_instance_nodes: [], habits: [],
  lifecycles: [
    lifecycle("task", TASK), lifecycle("goal", GOAL), lifecycle("commitment", PROMISE, verdict),
    lifecycle("expectation", WAIT),
  ],
});

const inputs: TreeInputs = {
  scopeLabels: { week: (n: number) => `W${n}`, month: () => "M", season: (name: string) => name },
  checkPrefix: "Check: ",
  delegationWaitTitle: (title) => title,
  capacityReason: "capacity",
  carriesMissed: () => "missed",
  compoundReason: "compound",
  cooldownReason: () => "cooldown",
};

function find(node: MindmapNode, id: string): MindmapNode | undefined {
  if (node.id === id) return node;
  return node.children.map((child) => find(child, id)).find((found) => found !== undefined);
}

/** The node as the views draw it, from the window's board as it stands. */
function drawn(id: string): MindmapNode {
  const held = useBoardStore.getState().board;
  const node = held === null ? undefined : find(treeOfBoard(held, inputs), id);
  if (node === undefined) throw new Error(`${id} is not drawn`);
  return node;
}

/** A publication as the change stream carries it, at the instant the board was loaded at. */
function publish(seq: number, changes: NonNullable<BoardChange["changes"]>): void {
  const now = useBoardStore.getState().board?.now ?? "";
  useBoardStore.getState().applyChange({ epoch: EPOCH, seq, revision: seq, now, changes });
}

const press = (id: string, fields: Record<string, unknown>): void =>
  items.forEach((listener) => listener({ epoch: EPOCH, revision: 2, items: [{ id, fields }] }));

let release: () => void = () => {};

async function holding(verdict: Verdict): Promise<void> {
  release();
  vi.mocked(loadMindmap).mockResolvedValue(currentBoard(board(verdict), { epoch: EPOCH, seq: 1, revision: 1 }));
  release = useBoardStore.getState().acquire();
  await waitFor(() => expect(useBoardStore.getState().board).not.toBeNull());
}

describe("a press as the views draw it, before any board event", () => {
  beforeEach(() => { items.clear(); });

  it.each<[Verdict, Verdict]>([
    ["unresolved", "kept"],
    ["kept", "broken"],
    ["broken", "unresolved"],
  ])("a Commitment pressed from %s reads %s", async (from, to) => {
    await holding(from);

    press(PROMISE, { verdict: to });

    const node = drawn(`commitment-${PROMISE}`);
    expect(node.verdict).toBe(to);
    render(<CardToast node={node} onDismiss={() => {}} />);
    expect(screen.getByText(`status:commitment.${to}`)).toBeInTheDocument();
  });

  it.each<[string, string, typeof TASK, Record<string, unknown>, Partial<MindmapNode>]>([
    ["a Task's status", `task-${TASK}`, TASK, { status: { kind: "ordinary", status: "done" } }, { status: "done" }],
    ["a Goal's status", `goal-${GOAL}`, GOAL, { status: "achieved" }, { status: "achieved" }],
    ["a wait's release", expectationNodeId(WAIT), WAIT, { status: "released" }, { status: "released" }],
    ["a Task's archive", `task-${TASK}`, TASK, { archival: "archived" }, { archived: true }],
    ["a Goal's archive", `goal-${GOAL}`, GOAL, { status: "archived" }, { archived: true }],
    ["a Commitment's archive", `commitment-${PROMISE}`, PROMISE, { archival: "archived" }, { archived: true }],
    ["a wait's archive", expectationNodeId(WAIT), WAIT, { archival: "archived" }, { archived: true }],
  ])("shows %s", async (_, id, rowId, fields, expected) => {
    await holding("unresolved");

    press(rowId, fields);

    expect(drawn(id)).toMatchObject(expected);
  });

  it("draws the pressed node before any view's tree is rebuilt, and hands the views the board after", async () => {
    await holding("unresolved");
    const node = drawn(`commitment-${PROMISE}`);
    const viewed = useBoardStore.getState().viewed;
    render(<CardToast node={node} onDismiss={() => {}} />);

    act(() => press(PROMISE, { verdict: "kept" }));

    expect(screen.getByText("status:commitment.kept")).toBeInTheDocument();
    expect(useBoardStore.getState().viewed).toBe(viewed);
    await waitFor(() => expect(useBoardStore.getState().viewed).toBe(useBoardStore.getState().board));
    expect(useBoardStore.getState().viewedIn).toBe("transition");
  });

  // The strip's and the large card's glyph is drawn by whoever owns them, who holds the tree's node:
  // the pressed node has to be handed to the drawing, or the mark waits for the tree.
  const glyph = (node: MindmapNode) => <text>{`glyph ${node.verdict}`}</text>;

  it("draws a Zen strip card's glyph before any view's tree is rebuilt", async () => {
    await holding("unresolved");
    const node = drawn(`commitment-${PROMISE}`);
    render(
      <ZenStrip
        label="Commitments" nodes={[node]} renderGlyph={glyph} selectedId={null} exemptedIds={new Set()}
        onSelect={() => {}} onOpenEditor={() => {}} onStepGlyph={() => {}} stepLabel="Cycle"
      />,
    );

    act(() => press(PROMISE, { verdict: "kept" }));

    expect(screen.getByText("glyph kept")).toBeInTheDocument();
  });

  it("draws a large Commitment card's glyph before any view's tree is rebuilt", async () => {
    await holding("unresolved");
    const node = drawn(`commitment-${PROMISE}`);
    render(
      <ZenJudgedCard
        node={node} path={[]} width={400} text={{ title: 22, path: 13, badge: 17, padding: 24, titleLines: 3 }}
        renderGlyph={glyph} onStep={() => {}} stepLabel="Cycle" onOpenEditor={() => {}}
      />,
    );

    act(() => press(PROMISE, { verdict: "kept" }));

    expect(screen.getByText("glyph kept")).toBeInTheDocument();
  });

  it("steps from what is on screen, not from the tree the view still holds", async () => {
    await holding("unresolved");
    const node = drawn(`commitment-${PROMISE}`);

    press(PROMISE, { verdict: "kept" });

    expect(currentNodeNow(node)?.verdict).toBe("kept");
  });

  it("draws the publication's row over a tree built from the paint, so the old value never shows", async () => {
    await holding("unresolved");
    press(PROMISE, { verdict: "kept" });
    const painted = drawn(`commitment-${PROMISE}`);
    render(<CardToast node={painted} onDismiss={() => {}} />);

    act(() => publish(2, { commitments: { set: [[`commitment-${PROMISE}`, promise("broken")]], del: [] } }));

    expect(screen.getByText("status:commitment.broken")).toBeInTheDocument();
  });

  it("leaves the views' board alone for a publication that changes nothing", async () => {
    await holding("unresolved");
    const viewed = useBoardStore.getState().viewed;

    publish(2, {});

    expect(useBoardStore.getState().board?.stamp.seq).toBe(2);
    expect(useBoardStore.getState().viewed).toBe(viewed);
  });

  it("takes a paint back from the views with a publication that changes nothing", async () => {
    await holding("unresolved");
    press(PROMISE, { verdict: "kept" });
    await waitFor(() => expect(useBoardStore.getState().viewed).toBe(useBoardStore.getState().board));

    publish(2, {});
    publish(3, {});

    expect(drawn(`commitment-${PROMISE}`).verdict).toBe("unresolved");
    expect(useBoardStore.getState().viewed?.load.commitments[0]?.verdict).toBe("unresolved");
  });

  it.each<[string, NonNullable<BoardChange["changes"]>, "now" | "transition"]>([
    ["changes a node's values", { commitments: { set: [[`commitment-${PROMISE}`, promise("kept")]], del: [] } }, "transition"],
    ["removes a node", { commitments: { set: [], del: [`commitment-${PROMISE}`] } }, "now"],
    ["adds a node", { commitments: { set: [[`commitment-${NEWCOMER}`, { ...promise("kept"), id: NEWCOMER }]], del: [] } }, "now"],
  ])("takes a publication that %s into the views %s", async (_, changes, how) => {
    await holding("unresolved");

    publish(2, changes);

    expect(useBoardStore.getState().viewed).toBe(useBoardStore.getState().board);
    expect(useBoardStore.getState().viewedIn).toBe(how);
  });

  it("is reported with the time since the key that made it", async () => {
    await holding("unresolved");
    fireEvent.keyDown(window, { key: "Enter" });

    press(PROMISE, { verdict: "kept" });

    await waitFor(() => expect(invoke).toHaveBeenCalledWith(
      "report_item_drawn", { revision: 2, drawMs: expect.any(Number), pressMs: expect.any(Number) },
    ));
  });

  it("is reported once the frame holding it has been drawn", async () => {
    await holding("unresolved");

    press(PROMISE, { verdict: "kept" });

    await waitFor(() => expect(invoke).toHaveBeenCalledWith(
      "report_item_drawn", { revision: 2, drawMs: expect.any(Number) },
    ));
  });
});
