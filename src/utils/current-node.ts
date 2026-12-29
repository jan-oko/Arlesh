import type { Commitment } from "@/api/commitments";
import type { Expectation } from "@/api/expectations";
import type { Goal } from "@/api/goals";
import type { MindmapLoad } from "@/api/mindmap";
import type { Task } from "@/api/tasks";
import {
  archivedOnItsRow, commitmentRowFields, expectationRowFields, goalRowFields, taskRowFields,
} from "@/utils/row-fields";
import type { NodeRow } from "@/utils/row-fields";
import type { MindmapNode } from "@/utils/tree-layout";

/**
 * A node as the board holds its row **now**, over a tree that may have been built from an earlier
 * board. A press paints its row at once and the views build their trees after (ADR 0017, *Three
 * stages*), so what draws or steps one node reads it through here rather than waiting for the tree.
 */

const indexes = new WeakMap<ReadonlyArray<NodeRow>, ReadonlyMap<unknown, NodeRow>>();

function rowsOf(load: MindmapLoad, node: MindmapNode): ReadonlyArray<NodeRow> | undefined {
  if (node.kind === "task") return load.tasks;
  if (node.kind === "goal") return load.goals;
  if (node.kind === "commitment") return load.commitments;
  return node.kind === "expectation" ? load.expectations : undefined;
}

/** The row `load` holds for `node`, when it is one a press can paint. */
export function rowOf(load: MindmapLoad, node: MindmapNode): NodeRow | undefined {
  const rows = rowsOf(load, node);
  if (rows === undefined) return undefined;
  let index = indexes.get(rows);
  if (index === undefined) {
    index = new Map(rows.map((row): [unknown, NodeRow] => [row.id, row]));
    indexes.set(rows, index);
  }
  return index.get(node.rowId);
}

// Which row type a node holds follows from its kind, which is what picked the list it came from.
const isTask = (node: MindmapNode, row: NodeRow): row is Task => node.kind === "task" && "delegate_to" in row;
const isGoal = (node: MindmapNode, row: NodeRow): row is Goal => node.kind === "goal" && "status" in row;
const isCommitment = (node: MindmapNode, row: NodeRow): row is Commitment => node.kind === "commitment" && "verdict" in row;
const isWait = (node: MindmapNode, row: NodeRow): row is Expectation => node.kind === "expectation" && "status" in row;

function fieldsOf(node: MindmapNode, row: NodeRow): Partial<MindmapNode> {
  if (isTask(node, row)) return taskRowFields(row);
  if (isGoal(node, row)) return goalRowFields(row);
  if (isCommitment(node, row)) return commitmentRowFields(row);
  return isWait(node, row) ? expectationRowFields(row) : {};
}

/**
 * `node` with what `row` says, when `row` is not the one it was built from; `node` itself otherwise.
 * What the tree derives (blocks, lifecycle, decorated titles) stays as the tree has it.
 */
export function withRow(node: MindmapNode, row: NodeRow | undefined): MindmapNode {
  if (row === undefined || node.sourceRow === undefined || row === node.sourceRow) return node;
  const held: MindmapNode = { ...node };
  delete held.archivedByHand;
  delete held.compound;
  const current: MindmapNode = { ...held, ...fieldsOf(node, row) };
  // A title the tree drew differently from the row's (a check, a wait, an iteration) stays drawn.
  if (node.rowTitle === undefined) current.title = row.title;
  if (archivedOnItsRow(current)) current.archived = true;
  return current;
}
