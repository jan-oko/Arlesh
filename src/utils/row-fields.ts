import { COMMITMENT_ARCHIVAL } from "@/api/commitments";
import type { Commitment } from "@/api/commitments";
import { EXPECTATION_ARCHIVAL } from "@/api/expectation-status";
import type { Expectation } from "@/api/expectations";
import type { Goal } from "@/api/goals";
import { TASK_ARCHIVAL } from "@/api/tasks";
import type { Task } from "@/api/tasks";
import { GOAL_STATUS } from "@/utils/status-mapping";
import type { MindmapNode } from "@/utils/tree-layout";

/**
 * What a node takes straight from its row, spelled once: the tree is built with these, and a node
 * drawn ahead of the tree (`current-node.ts`) takes them from the row the board holds now.
 */

/** The row a node was built from. */
export type NodeRow = Task | Goal | Commitment | Expectation;

export function taskRowFields(task: Task) {
  return {
    sourceRow: task,
    status: task.status.status,
    taskStatus: task.status,
    timeScope: task.time_scope,
    onScopeExit: task.on_scope_exit,
    plan: task.plan,
    dueScope: task.due_scope ?? null,
    backlogged: task.archival === TASK_ARCHIVAL.BACKLOG,
    ...(task.archival === TASK_ARCHIVAL.ARCHIVED ? { archivedByHand: true } : {}),
    agentic: task.agentic,
    delegate: task.delegate_to,
    asynchronous: task.asynchronous,
    ...(task.compound === true ? { compound: true } : {}),
    asyncTemplate: task.async_template ?? null,
    agenticBrief: task.agentic_brief ?? null,
    position: task.position,
    isPrivate: task.is_private,
    tagIds: task.tag_ids,
  };
}

export function goalRowFields(goal: Goal) {
  return {
    sourceRow: goal,
    status: goal.status,
    timeScope: goal.time_scope,
    onScopeExit: goal.on_scope_exit,
    position: goal.position,
    isPrivate: goal.is_private,
    tagIds: goal.tag_ids,
  };
}

export function commitmentRowFields(commitment: Commitment) {
  return {
    sourceRow: commitment,
    verdict: commitment.verdict,
    verdictWindow: commitment.verdict_window ?? null,
    ...(commitment.archival === COMMITMENT_ARCHIVAL.ARCHIVED ? { archivedByHand: true } : {}),
    timeScope: commitment.time_scope,
    position: commitment.position,
    isPrivate: commitment.is_private,
    tagIds: commitment.tag_ids,
  };
}

export function expectationRowFields(expectation: Expectation) {
  return {
    sourceRow: expectation,
    status: expectation.status,
    archived: expectation.archival === EXPECTATION_ARCHIVAL.ARCHIVED,
    checkEvery: expectation.check_every ?? null,
    checkStarting: expectation.check_starting ?? null,
    timeScope: expectation.time_scope,
    position: expectation.position,
    isPrivate: expectation.is_private,
    tagIds: expectation.tag_ids,
  };
}

/**
 * Whether the node's own row says it is archived. A board's lifecycle says so too, but a press paints
 * the row before the board is derived (ADR 0017, *Three stages*), so the row is not to be overruled.
 */
export function archivedOnItsRow(node: MindmapNode): boolean {
  if (node.kind === "goal") return node.status === GOAL_STATUS.ARCHIVED;
  if (node.kind === "expectation") return node.archived === true;
  return node.archivedByHand === true;
}
