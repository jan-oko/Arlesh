// What the clipboard marks, and what its chip lists: the nodes of a pending cut or copy.

import type { Clipboard, ClipboardOperation } from "@/stores/use-clipboard-store";
import type { MindmapNode } from "@/utils/tree-layout";

/** The drawn nodes the clipboard marks, and how: a cut's are faded as well as outlined. */
export interface ClipboardMarks {
  ids: ReadonlySet<string>;
  /** `null` while nothing is cut or copied. */
  operation: ClipboardOperation | null;
}

/** Nothing on the clipboard, as one value so what is worked out from it stays the same. */
const NONE: ReadonlySet<string> = new Set<string>();

/** The ids a pending cut or copy names; empty for an empty clipboard. */
export function clipboardNodeIds(clipboard: Clipboard | null): ReadonlySet<string> {
  return clipboard === null ? NONE : new Set(clipboard.nodeIds);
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
 * The drawn nodes to mark: each cut or copied node and everything beneath it. `tree` is the loaded
 * board, which says what sits beneath such a node even when the view is entered below it; `drawn`
 * is what the view shows, which also holds nodes that are only drawn (a folded run of Habit
 * history).
 */
export function drawnMarks(tree: MindmapNode, drawn: MindmapNode, held: ReadonlySet<string>): ReadonlySet<string> {
  return held.size === 0 ? NONE : atOrBeneath(drawn, atOrBeneath(tree, held));
}

/** The nodes that were cut or copied, in tree order, leaving out one that sits beneath another. */
export function listedClipboardNodes(tree: MindmapNode, held: ReadonlySet<string>): MindmapNode[] {
  const listed: MindmapNode[] = [];
  function visit(node: MindmapNode): void {
    if (held.has(node.id)) { listed.push(node); return; }
    for (const child of node.children) visit(child);
  }
  if (held.size > 0) visit(tree);
  return listed;
}

/** `ids` without those no longer on the board. */
export function remainingClipboardIds(tree: MindmapNode, ids: readonly string[]): string[] {
  const onBoard = atOrBeneath(tree, new Set([tree.id]));
  return ids.filter((id) => onBoard.has(id));
}
