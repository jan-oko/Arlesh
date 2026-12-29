import { useMemo } from "react";
import { useBoardStore } from "@/stores/use-board-store";
import { rowOf, withRow } from "@/utils/current-node";
import type { MindmapNode } from "@/utils/tree-layout";

/**
 * The node as it is to be drawn: what its view's tree says, under the row the board holds now. A
 * press re-renders only what draws the pressed node; the view's tree follows.
 */
export function useDrawnNode(node: MindmapNode): MindmapNode;
export function useDrawnNode(node: MindmapNode | undefined): MindmapNode | undefined;
export function useDrawnNode(node: MindmapNode | undefined): MindmapNode | undefined {
  const row = useBoardStore((state) =>
    node === undefined || state.board === null ? undefined : rowOf(state.board.load, node));
  return useMemo(() => (node === undefined ? undefined : withRow(node, row)), [node, row]);
}

/** The same, for an action: what it steps from is what is on screen, however old its tree. */
export function currentNodeNow(node: MindmapNode | undefined): MindmapNode | undefined {
  const { board } = useBoardStore.getState();
  return node === undefined || board === null ? node : withRow(node, rowOf(board.load, node));
}
