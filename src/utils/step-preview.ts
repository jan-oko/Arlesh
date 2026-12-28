import type { TaskStatus } from "@/api/tasks";
import { toggledExpectationStatus } from "@/api/expectation-status";
import { isDelegationWait } from "@/utils/derived-wait";
import { statusCycleLands, verdictCycleNext } from "@/utils/rule-tables";
import { taskStatusOf, toggledGoalStatus } from "@/utils/status-mapping";
import { isNodeBlocked } from "@/utils/tree-layout";
import type { MindmapNode } from "@/utils/tree-layout";

/** What one step of a node's status would do, to show before it is asked for. */
export type StepPreview =
  | { kind: "blocked" }
  /** The node as the step would leave it. */
  | { kind: "lands"; node: MindmapNode }
  /** Nothing to show: the kind has no status to step, or the step would be refused. */
  | { kind: "none" };

const NOTHING: StepPreview = { kind: "none" };

function taskPreview(node: MindmapNode): StepPreview {
  const lands: TaskStatus | null = statusCycleLands({
    current: taskStatusOf(node),
    floor: node.subItems?.floor ?? "todo",
    open: (node.subItems?.open ?? 0) > 0,
    compound: node.compound === true,
  });
  if (lands === null) return NOTHING;
  return { kind: "lands", node: { ...node, status: lands.status, taskStatus: lands } };
}

/**
 * The preview of the step `useResultCycle` asks for. Nothing is decided here: a Task's and a
 * Commitment's next value are the backend's rules served as tables, and a Goal's and a wait's are
 * the same toggles their writers send.
 */
export function stepPreview(node: MindmapNode): StepPreview {
  if ((node.kind === "task" || node.kind === "goal") && isNodeBlocked(node)) return { kind: "blocked" };
  switch (node.kind) {
    case "task":
      return taskPreview(node);
    case "goal":
      return { kind: "lands", node: { ...node, status: toggledGoalStatus(node.status) } };
    case "commitment":
      return { kind: "lands", node: { ...node, verdict: verdictCycleNext(node.verdict ?? "unresolved") } };
    case "expectation":
      return isDelegationWait(node)
        ? NOTHING
        : { kind: "lands", node: { ...node, status: toggledExpectationStatus(node.status) } };
    default:
      return NOTHING;
  }
}
