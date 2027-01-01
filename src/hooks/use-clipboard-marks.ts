import { useMemo } from "react";
import { useClipboardStore } from "@/stores/use-clipboard-store";
import { cutNodeIds, drawnCutMarks } from "@/utils/cut-marks";
import type { MindmapNode } from "@/utils/tree-layout";

/** The drawn nodes to mark as cut, worked out once per change of the clipboard or the tree. */
export function useCutMarks(tree: MindmapNode, drawn: MindmapNode): ReadonlySet<string> {
  const clipboard = useClipboardStore((s) => s.clipboard);
  return useMemo(() => drawnCutMarks(tree, drawn, cutNodeIds(clipboard)), [tree, drawn, clipboard]);
}
