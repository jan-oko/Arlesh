import type { MindmapNode } from "./tree-layout";
import { findNode } from "./mindmap-tree";
import { canAdoptChildren } from "./node-meta";
import { nodeRefusal, pasteRefusal, PASTE_REFUSAL } from "./paste-refusal";
import type { PasteRefusal } from "./paste-refusal";
import { hasAncestorIn, topLevelInBoardOrder } from "./top-level-nodes";

/** What dropping the dragged nodes on one target would do. */
export interface DropPlan {
  /** The nodes to re-parent, in board order: the topmost of those the target takes. */
  moving: string[];
  /** Why each of the others stays where it is. */
  refusals: PasteRefusal[];
}

/**
 * The dragged nodes that could move somewhere, topmost only — what the drag is carrying.
 */
export function carriedNodeIds(tree: MindmapNode, sources: readonly string[]): string[] {
  const movable = sources.filter((id) => {
    const node = findNode(tree, id);
    return node !== undefined && nodeRefusal(node) === null;
  });
  return topLevelInBoardOrder(tree, movable);
}

/**
 * Why `id` cannot move under `target`: the rule a cut and paste is held to. `drawn` is the tree on
 * the canvas, which alone holds the folded Habit runs.
 */
function dropRefusal(tree: MindmapNode, drawn: MindmapNode, id: string, target: MindmapNode): PasteRefusal | null {
  const refusal = pasteRefusal(tree, id, target, false);
  if (refusal?.reason !== PASTE_REFUSAL.GONE) return refusal;
  // Absent from the loaded tree but on the canvas: a drawing, not a node that has gone.
  const node = findNode(drawn, id);
  return node === undefined ? refusal : nodeRefusal(node);
}

/**
 * The drop of `sources` onto `targetId`, or `null` when the target does not take it: nothing can go
 * there, or the target is one of the moving nodes or beneath one.
 */
export function planDrop(
  tree: MindmapNode,
  drawn: MindmapNode,
  sources: readonly string[],
  targetId: string,
): DropPlan | null {
  const target = findNode(tree, targetId);
  if (target === undefined || !canAdoptChildren(target)) return null;

  const verdicts = sources.map((id) => ({ id, refusal: dropRefusal(tree, drawn, id, target) }));
  const moving = topLevelInBoardOrder(tree, verdicts.filter((v) => v.refusal === null).map((v) => v.id));
  const movesIntoItself = moving.some((id) => {
    const node = findNode(tree, id);
    return node !== undefined && findNode(node, targetId) !== undefined;
  });
  if (moving.length === 0 || movesIntoItself) return null;

  const movingIds = new Set(moving);
  const refusals = verdicts.flatMap(({ id, refusal }) =>
    // A node beneath a moving one travels with it, so it was not left behind.
    refusal === null || hasAncestorIn(tree, id, movingIds) ? [] : [refusal]);
  return { moving, refusals };
}
