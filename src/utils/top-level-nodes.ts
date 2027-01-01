import type { MindmapNode } from "./tree-layout";
import { collectAllNodeIds, findParent } from "./mindmap-tree";

/** Whether any ancestor of `id` is in `ids`. */
export function hasAncestorIn(tree: MindmapNode, id: string, ids: ReadonlySet<string>): boolean {
  let parent = findParent(tree, id);
  while (parent !== null) {
    if (ids.has(parent.id)) return true;
    parent = findParent(tree, parent.id);
  }
  return false;
}

/**
 * The nodes of `ids` that have no ancestor among them — the ones a move of several has to
 * re-parent, since the rest travel with them — in board order, so their relative order survives.
 */
export function topLevelInBoardOrder(tree: MindmapNode, ids: readonly string[]): string[] {
  const selected = new Set(ids);
  const boardOrder = collectAllNodeIds(tree);
  return ids
    .filter((id) => !hasAncestorIn(tree, id, selected))
    .sort((a, b) => boardOrder.indexOf(a) - boardOrder.indexOf(b));
}
