import { describe, expect, it } from "vitest";
import { NO_OVERLAY, paintLoad, uncovered, withItem } from "./board-overlay";
import type { BoardItem } from "@/api/board";
import type { MindmapLoad } from "@/api/mindmap";
import type { Task } from "@/api/tasks";

const at = { epoch: "run", revision: 4 };

const moved: BoardItem = { epoch: "run", revision: 5, items: [{ id: "a", fields: { parent_id: "b" } }] };

describe("withItem", () => {
  it("takes off what a refused write was shown to do", () => {
    const shown = withItem(NO_OVERLAY, moved, at);
    expect(withItem(shown, { ...moved, withdrawn: true }, at).painted.size).toBe(0);
  });

  it("keeps what a later write painted over the same node", () => {
    const later = withItem(withItem(NO_OVERLAY, moved, at), { ...moved, revision: 6 }, at);
    expect(withItem(later, { ...moved, withdrawn: true }, at)).toBe(later);
  });
});

const row = (id: string, title: string): Task => ({ id, title }) as unknown as Task;
const board = (...tasks: Task[]): MindmapLoad => ({ tasks, lifecycles: [] }) as unknown as MindmapLoad;
const copied: BoardItem = {
  epoch: "run", revision: 5, items: [],
  added: { tasks: [row("copy", "Buy paint")], facts: { "task-copy": { inherited_agentic: true } } },
};

describe("whole new nodes", () => {
  it("are shown beside the board's own, which is not changed", () => {
    const load = board(row("a", "Buy paint"));
    const painted = paintLoad(load, withItem(NO_OVERLAY, copied, at));
    expect(painted.tasks.map((task) => task.id)).toEqual(["a", "copy"]);
    expect(painted.facts).toEqual({ "task-copy": { inherited_agentic: true } });
    expect(load.tasks).toHaveLength(1);
  });

  it("are not drawn twice by a board that already holds them", () => {
    const load = board(row("copy", "Buy paint"));
    expect(paintLoad(load, withItem(NO_OVERLAY, copied, at)).tasks).toHaveLength(1);
  });

  it("go when the write is refused", () => {
    const shown = withItem(NO_OVERLAY, copied, at);
    expect(paintLoad(board(), withItem(shown, { ...copied, withdrawn: true }, at)).tasks).toEqual([]);
  });

  it("go with the first board that holds their write", () => {
    const shown = withItem(NO_OVERLAY, copied, at);
    expect(uncovered(shown, at).added).toHaveLength(1);
    expect(uncovered(shown, { epoch: "run", revision: 5 }).added).toEqual([]);
  });

  it("are kept apart when one copy is pasted twice", () => {
    const again: BoardItem = { ...copied, revision: 6, added: { tasks: [row("second", "Buy paint")] } };
    const shown = withItem(withItem(NO_OVERLAY, copied, at), again, at);
    expect(paintLoad(board(), shown).tasks.map((task) => task.id)).toEqual(["copy", "second"]);
  });
});
