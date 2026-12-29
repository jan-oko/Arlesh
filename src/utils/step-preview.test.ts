import { describe, expect, it } from "vitest";
import { stepPreview } from "./step-preview";
import { agentic, ordinary } from "@/utils/status-mapping";
import { storedRowId } from "@/test/stored-id";
import type { MindmapNode } from "@/utils/tree-layout";

function node(extra: Partial<MindmapNode>): MindmapNode {
  return { id: "n", kind: "task", title: "n", position: 0, tagIds: [], children: [], ...extra };
}

/** What the preview would show: the landed status or verdict, or the kind of no-answer. */
function shows(extra: Partial<MindmapNode>): string | undefined {
  const preview = stepPreview(node(extra));
  if (preview.kind !== "lands") return preview.kind;
  return preview.node.kind === "commitment" ? preview.node.verdict : preview.node.status;
}

describe("stepPreview", () => {
  it.each([
    ["an ordinary Task", { taskStatus: ordinary("todo") }, "in_progress"],
    ["an Agentic Task", { taskStatus: agentic("on_agent") }, "doing"],
    ["a Task held by its sub-items", { taskStatus: ordinary("done"), subItems: { floor: "started", open: 0 } }, "started"],
    ["a Task with open sub-items", { taskStatus: ordinary("in_progress"), subItems: { floor: "todo", open: 1 } }, "none"],
    ["a Compound Task", { taskStatus: ordinary("todo"), compound: true }, "none"],
    ["a blocked Task", { taskStatus: ordinary("todo"), blockReasons: ["x"] }, "blocked"],
    ["a Goal", { kind: "goal", status: "active" }, "achieved"],
    ["an achieved Goal", { kind: "goal", status: "achieved" }, "active"],
    ["a blocked Goal", { kind: "goal", status: "active", blockReasons: ["x"] }, "blocked"],
    ["a Commitment", { kind: "commitment", verdict: "unresolved" }, "kept"],
    ["a wait", { kind: "expectation", status: "pending" }, "released"],
    ["a delegated Task's wait", { kind: "expectation", status: "pending", origin: { kind: "delegation_wait", task_id: storedRowId(3) } }, "none"],
    ["a Project", { kind: "project", status: "active" }, "none"],
    ["an Info", { kind: "info" }, "none"],
  ] satisfies Array<[string, Partial<MindmapNode>, string]>)("previews %s", (_, extra, expected) => {
    expect(shows(extra)).toBe(expected);
  });
});
