import { useEffect, useMemo } from "react";
import { useMindmapData } from "@/components/MindmapView/use-mindmap-data";
import { useClipboardStore } from "@/stores/use-clipboard-store";
import { cutNodeIds, listedCutNodes, remainingCutIds } from "@/utils/cut-marks";
import type { MindmapNode } from "@/utils/tree-layout";

/**
 * The nodes of the pending cut, as the chip lists them. It also keeps the cut to what is on the
 * board: a cut node deleted meanwhile leaves it, and a cut left with none ends.
 *
 * It reads a tree of the whole board, so only mount its caller while something is cut.
 */
export function useCutNodes(): MindmapNode[] {
  const { tree, isLoading } = useMindmapData();
  const clipboard = useClipboardStore((s) => s.clipboard);
  const setClipboard = useClipboardStore((s) => s.setClipboard);

  useEffect(() => {
    // A board not read yet holds none of them, which says nothing about whether they are gone.
    if (isLoading || tree.children.length === 0 || clipboard?.operation !== "cut") return;
    const remaining = remainingCutIds(tree, clipboard.nodeIds);
    if (remaining.length === clipboard.nodeIds.length) return;
    setClipboard(remaining.length === 0 ? null : { ...clipboard, nodeIds: remaining });
  }, [tree, isLoading, clipboard, setClipboard]);

  return useMemo(() => listedCutNodes(tree, cutNodeIds(clipboard)), [tree, clipboard]);
}
