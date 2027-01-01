import { useEffect, useMemo } from "react";
import { useMindmapData } from "@/components/MindmapView/use-mindmap-data";
import { useClipboardStore } from "@/stores/use-clipboard-store";
import { clipboardNodeIds, listedClipboardNodes, remainingClipboardIds } from "@/utils/clipboard-marks";
import type { MindmapNode } from "@/utils/tree-layout";

/**
 * The nodes of the pending cut or copy, as the chip lists them. It also keeps the clipboard to what
 * is on the board: a node on it deleted meanwhile leaves it, and one left with none ends.
 *
 * It reads a tree of the whole board, so only mount its caller while something is on the clipboard.
 */
export function useClipboardNodes(): MindmapNode[] {
  const { tree, isLoading } = useMindmapData();
  const clipboard = useClipboardStore((s) => s.clipboard);
  const setClipboard = useClipboardStore((s) => s.setClipboard);

  useEffect(() => {
    // A board not read yet holds none of them, which says nothing about whether they are gone.
    if (isLoading || tree.children.length === 0 || clipboard === null) return;
    const remaining = remainingClipboardIds(tree, clipboard.nodeIds);
    if (remaining.length === clipboard.nodeIds.length) return;
    setClipboard(remaining.length === 0 ? null : { ...clipboard, nodeIds: remaining });
  }, [tree, isLoading, clipboard, setClipboard]);

  return useMemo(() => listedClipboardNodes(tree, clipboardNodeIds(clipboard)), [tree, clipboard]);
}
