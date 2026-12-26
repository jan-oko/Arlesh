import type { MindmapNode } from "@/utils/tree-layout";

/** What `Enter` can change on a node, as one comparable value: its status, or its verdict. */
export function stateSignature(node: MindmapNode): string {
  return JSON.stringify([node.status ?? null, node.taskStatus ?? null, node.verdict ?? null]);
}
