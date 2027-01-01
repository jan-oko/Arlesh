import { useMemo } from "react";
import { useClipboardStore } from "@/stores/use-clipboard-store";
import { clipboardNodeIds, drawnMarks, type ClipboardMarks } from "@/utils/clipboard-marks";
import type { MindmapNode } from "@/utils/tree-layout";

/** The drawn nodes to mark as cut or copied, worked out once per change of the clipboard or the tree. */
export function useClipboardMarks(tree: MindmapNode, drawn: MindmapNode): ClipboardMarks {
  const clipboard = useClipboardStore((s) => s.clipboard);
  return useMemo(
    () => ({ ids: drawnMarks(tree, drawn, clipboardNodeIds(clipboard)), operation: clipboard?.operation ?? null }),
    [tree, drawn, clipboard],
  );
}
