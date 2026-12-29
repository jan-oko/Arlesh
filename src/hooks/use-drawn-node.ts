import { useMemo, useRef } from "react";
import { usePanel } from "@/hooks/use-panel";
import { useBoardStore } from "@/stores/use-board-store";
import { rowOf, withRow } from "@/utils/current-node";
import type { MindmapNode } from "@/utils/tree-layout";

/**
 * The node as it is to be drawn: what its view's tree says, under the row the board holds now. A
 * press re-renders only what draws the pressed node; the view's tree follows. A view beside the one
 * in use hears of no row: it draws what its tree says (`use-viewed-board.ts`), so a board change
 * renders none of its nodes.
 */
export function useDrawnNode(node: MindmapNode): MindmapNode;
export function useDrawnNode(node: MindmapNode | undefined): MindmapNode | undefined;
export function useDrawnNode(node: MindmapNode | undefined): MindmapNode | undefined {
  const { inUse } = usePanel();
  // The row last read in use, and for which node: held over a spell beside, so nothing flips back.
  const held = useRef<{ node: MindmapNode; row: ReturnType<typeof rowOf> } | null>(null);
  const row = useBoardStore((state) => {
    if (node === undefined || state.board === null) return undefined;
    if (!inUse.getState().live) return held.current?.node === node ? held.current.row : undefined;
    const current = rowOf(state.board.load, node);
    held.current = { node, row: current };
    return current;
  });
  return useMemo(() => (node === undefined ? undefined : withRow(node, row)), [node, row]);
}

/** The same, for an action: what it steps from is what is on screen, however old its tree. */
export function currentNodeNow(node: MindmapNode | undefined): MindmapNode | undefined {
  const { board } = useBoardStore.getState();
  return node === undefined || board === null ? node : withRow(node, rowOf(board.load, node));
}
