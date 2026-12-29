import { describe, it, expect, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { renderHook, waitFor } from "@testing-library/react";
import { useListData } from "./use-list-data";
import type { MindmapLoad } from "@/api/mindmap";
import { invokedCommands } from "@/test/command-mock";
import { currentBoard } from "@/test/current-board";
import { storedRowId } from "@/test/stored-id";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

// A stable object, as the real hook's `useMemo` gives: a fresh one each render would loop.
const SCOPE_LABELS = {
  unscoped: "Unscoped",
  unplanned: "Unplanned",
  week: (n: number) => `W${n}`,
  month: (m: number) => `M${m}`,
  season: (name: string) => name,
  duration: (count: number, kind: string) => `${count} ${kind}`,
};
vi.mock("@/hooks/use-scope-labels", () => ({ useScopeLabels: () => SCOPE_LABELS }));

const task = (row: number, title: string): MindmapLoad["tasks"][number] => ({
  id: storedRowId(row), title, parent_type: "domain", parent_id: storedRowId(1),
  status: { kind: "ordinary", status: "todo" }, delegate_to: null, agentic: null, asynchronous: false,
  time_scope: null, on_scope_exit: null, plan: null, archival: "live", tag_ids: [], position: row, is_private: false,
});

const LOAD: MindmapLoad = {
  domains: [{
    id: storedRowId(1), title: "Work", description: null, subtype: "aspect", parent_id: null, color: null,
    status: null, knowledge_base_directory: null, position: 0, is_private: false,
  }],
  tasks: [task(1, "Write"), task(2, "Review")],
  task_dependencies: [{ task_id: storedRowId(2), dependency_type: "task", dependency_id: storedRowId(1) }],
  goals: [], commitments: [], expectations: [], infos: [], flows: [], flow_goals: [], flow_tasks: [],
  flow_commitments: [], flow_expectations: [], flow_cycles: [], flow_dependencies: [], block_reasons: [],
  flow_instance_nodes: [], lifecycles: [], habits: [],
};

describe("useListData", () => {
  // Asking the backend for the edges derives the whole board again, holding the Replica's only
  // database connection: every board change then made the next press wait it out.
  it("takes dependency edges from the board it holds, asking the backend nothing more", async () => {
    vi.mocked(invoke).mockImplementation((command: string) =>
      Promise.resolve(command === "load_mindmap" ? currentBoard(LOAD) : null));

    const { result } = renderHook(() => useListData());

    await waitFor(() => expect(result.current.rows).toHaveLength(2));
    const review = result.current.rows.find((row) => row.node.title === "Review");
    expect(review?.dependencyRefs).toHaveLength(1);
    expect(invokedCommands()).not.toContain("list_all_task_dependencies");
  });
});
