import { habitOrigin } from "@/api/node-id";
import type { MindmapNode } from "@/utils/tree-layout";

/**
 * The sibling `node` changes places with when it is moved one way among its parent's children, if
 * there is one.
 *
 * A Habit's occurrence is numbered by its iteration, not placed by the user, so an ordinary item
 * moves past the occurrences to the next ordinary sibling. An occurrence moved by hand changes
 * places with whatever is next to it.
 */
export function reorderPartner(
  siblings: readonly MindmapNode[],
  node: MindmapNode,
  direction: 1 | -1,
): MindmapNode | undefined {
  const at = siblings.indexOf(node);
  if (at === -1) return undefined;
  const ahead = direction === 1 ? siblings.slice(at + 1) : siblings.slice(0, at).reverse();
  if (habitOrigin(node.origin) !== undefined) return ahead[0];
  return ahead.find((sibling) => habitOrigin(sibling.origin) === undefined);
}
