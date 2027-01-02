import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, act } from "@testing-library/react";
import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { useMoveDrop } from "./use-move-drop";
import { PASTE_REFUSAL } from "@/utils/paste-refusal";
import type { DragDrop } from "@/components/MindmapView/use-drag";
import type { MindmapNode, NodeKind } from "@/utils/tree-layout";
import { fixtureRowId } from "@/test/node-fixture";
import { storedRowId } from "@/test/stored-id";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, options?: { count?: number }) =>
      options?.count === undefined ? key : `${key}:${options.count}`,
  }),
}));

function node(id: string, kind: NodeKind, children: MindmapNode[] = []): MindmapNode {
  return { id, ...fixtureRowId(id), kind, title: id, position: 0, tagIds: [], children };
}

const TREE = node("domain-1", "domain", [
  node("task-2", "task"),
  node("goal-3", "goal"),
  node("project-4", "project"),
]);

const DROP: DragDrop = { ids: ["task-2", "goal-3"], targetId: "project-4", position: 5, refusals: [] };

const WINDOW = { start_id: {}, end_id: {} };

interface Backend {
  commands: Array<{ command: string; args: unknown }>;
  fail: boolean;
  conflicting: boolean;
}

function installBackend(): Backend {
  const backend: Backend = { commands: [], fail: false, conflicting: false };
  vi.mocked(tauriInvoke).mockImplementation((command, args) => {
    if (command === "open_gesture") return Promise.resolve("gesture-1");
    if (command === "close_gesture") return Promise.resolve(null);
    backend.commands.push({ command, args });
    if (command === "reparent_scope_conflicts") {
      const id = (args as { nodeId: string }).nodeId;
      return Promise.resolve({
        ancestor_time_scope: WINDOW,
        conflicts: backend.conflicting ? [{ node_type: "task", node_id: id }] : [],
      });
    }
    return backend.fail ? Promise.reject(new Error("refused")) : Promise.resolve([]);
  });
  return backend;
}

let backend: Backend;
beforeEach(() => { backend = installBackend(); });

function setup(confirmed = true) {
  const confirmScopeClamp = vi.fn().mockResolvedValue(confirmed);
  const settle = vi.fn().mockResolvedValue(undefined);
  const showToast = vi.fn();
  const { result } = renderHook(() => useMoveDrop({ tree: TREE, confirmScopeClamp, settle, showToast }));
  const drop = (value: DragDrop) => act(() => result.current(value));
  return { drop, confirmScopeClamp, settle, showToast };
}

function gestures(): Array<{ name: string; steps: Array<Record<string, unknown>> }> {
  return backend.commands
    .filter((c) => c.command === "run_gesture")
    .map((c) => c.args as { name: string; steps: Array<Record<string, unknown>> });
}

describe("useMoveDrop", () => {
  it("moves every node in one gesture, at consecutive positions", async () => {
    const { drop, confirmScopeClamp, settle, showToast } = setup();

    await drop(DROP);

    expect(gestures()).toHaveLength(1);
    expect(gestures()[0]?.steps).toEqual([
      { op: "move", kind: "task", id: storedRowId(2), parent_kind: "project", parent: storedRowId(4), position: 5 },
      { op: "move", kind: "goal", id: storedRowId(3), parent_kind: "project", parent: storedRowId(4), position: 6 },
    ]);
    expect(confirmScopeClamp).not.toHaveBeenCalled();
    expect(settle).toHaveBeenCalled();
    expect(showToast).not.toHaveBeenCalled();
  });

  it("asks about every clamp at once and makes them in the same gesture", async () => {
    backend.conflicting = true;
    const { drop, confirmScopeClamp } = setup();

    await drop(DROP);

    expect(confirmScopeClamp).toHaveBeenCalledTimes(1);
    expect(confirmScopeClamp.mock.calls[0]?.[0]).toHaveLength(2);
    expect(gestures()).toHaveLength(1);
    expect(gestures()[0]?.steps.map((s) => s["op"])).toEqual(["update_task", "update_task", "move", "move"]);
  });

  it("moves nothing when the clamp prompt is cancelled", async () => {
    backend.conflicting = true;
    const { drop, showToast } = setup(false);

    await drop({ ...DROP, refusals: [{ reason: PASTE_REFUSAL.ASPECT }] });

    expect(gestures()).toHaveLength(0);
    expect(showToast).not.toHaveBeenCalled();
  });

  it("names what was left behind, on the target", async () => {
    const { drop, showToast } = setup();

    await drop({ ...DROP, refusals: [{ reason: PASTE_REFUSAL.ASPECT }] });

    expect(showToast).toHaveBeenCalledWith({ nodeId: "project-4", message: "pasteSkippedAspect:1" });
  });

  it("says once that a Flow kept the dragged nodes out", async () => {
    const { drop, showToast } = setup();

    await drop({ ...DROP, refusals: [{ reason: PASTE_REFUSAL.INTO_FLOW }, { reason: PASTE_REFUSAL.INTO_FLOW }] });

    expect(showToast).toHaveBeenCalledWith({ nodeId: "project-4", message: "pasteSkippedInsideFlowMoved:2" });
  });

  it("says a refused move failed, along with what was left behind", async () => {
    backend.fail = true;
    const { drop, showToast } = setup();

    await drop({ ...DROP, refusals: [{ reason: PASTE_REFUSAL.ASPECT }] });

    expect(showToast).toHaveBeenCalledWith({
      nodeId: "project-4", message: "pasteSkippedAspect:1 warnings:moveFailed",
    });
  });
});
