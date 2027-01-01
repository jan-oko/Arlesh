// What a pending cut marks, and what it lists. A copy marks nothing.

import type { Clipboard } from "@/stores/use-clipboard-store";
import type { MindmapNode } from "@/utils/tree-layout";

/** Nothing cut, as one value so what is worked out from it stays the same. */
const NONE: ReadonlySet<string> = new Set<string>();

/** The ids a pending cut names; empty for a copy and for an empty clipboard. */
export function cutNodeIds(clipboard: Clipboard | null): ReadonlySet<string> {
  return clipboard === null || clipboard.operation !== "cut" ? NONE : new Set(clipboard.nodeIds);
}

/** The ids in `root` that are in `marked` or beneath a node that is. One walk. */
function atOrBeneath(root: MindmapNode, marked: ReadonlySet<string>): ReadonlySet<string> {
  const found = new Set<string>();
  function visit(node: MindmapNode, beneath: boolean): void {
    const isMarked = beneath || marked.has(node.id);
    if (isMarked) found.add(node.id);
    for (const child of node.children) visit(child, isMarked);
  }
  visit(root, false);
  return found;
}

/**
 * The drawn nodes to mark as cut: each cut node and everything beneath it. `tree` is the loaded
 * board, which says what sits beneath a cut node even when the view is entered below it; `drawn` is
 * what the view shows, which also holds nodes that are only drawn (a folded run of Habit history).
 */
export function drawnCutMarks(tree: MindmapNode, drawn: MindmapNode, cut: ReadonlySet<string>): ReadonlySet<string> {
  return cut.size === 0 ? NONE : atOrBeneath(drawn, atOrBeneath(tree, cut));
}

/** The nodes that were cut, in tree order, leaving out one that sits beneath another. */
export function listedCutNodes(tree: MindmapNode, cut: ReadonlySet<string>): MindmapNode[] {
  const listed: MindmapNode[] = [];
  function visit(node: MindmapNode): void {
    if (cut.has(node.id)) { listed.push(node); return; }
    for (const child of node.children) visit(child);
  }
  if (cut.size > 0) visit(tree);
  return listed;
}

/** `ids` without those no longer on the board. */
export function remainingCutIds(tree: MindmapNode, ids: readonly string[]): string[] {
  const held = atOrBeneath(tree, new Set([tree.id]));
  return ids.filter((id) => held.has(id));
}
