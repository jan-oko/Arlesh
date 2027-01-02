import { useCallback } from "react";
import type { MindmapNode } from "@/utils/tree-layout";
import type { ContextMenuAction } from "@/components/NodeContextMenu/context-action";
import { CONTEXT_ACTION } from "@/components/NodeContextMenu/context-action";
import { CLIPBOARD_OP } from "@/stores/use-clipboard-store";

interface ClipboardEntry {
  operation: "cut" | "copy";
  nodeIds: string[];
}

interface Options {
  findNodeById: (id: string) => MindmapNode | undefined;
  enterSubtree: (id: string) => void;
  setEditingNodeId: (id: string | null) => void;
  setClipboard: (entry: ClipboardEntry | null) => void;
  clipboard: ClipboardEntry | null;
  /** Copies the named nodes, leaving out what cannot be held. */
  onCopy: (ids: string[]) => void;
  onPaste: (targetId: string) => void;
  toggleCollapsed: (id: string) => void;
  onDelete: (ids: string[]) => void;
  onNewFlow: (parentId: string) => void;
  onConvertToFlow: (nodeId: string) => void;
  onStartFlow: (flowId: string) => void;
  /** Archives the node by hand, or unarchives it. */
  onToggleArchive: (nodeId: string) => void;
  /** Opens the node's editor. */
  onEdit: (nodeId: string) => void;
}

interface Result {
  onContextAction: (nodeId: string, action: ContextMenuAction) => void;
}

export function useContextAction({
  findNodeById, enterSubtree, setEditingNodeId,
  setClipboard, clipboard, onCopy, onPaste, toggleCollapsed, onDelete, onNewFlow, onConvertToFlow, onStartFlow, onToggleArchive, onEdit,
}: Options): Result {
  const onContextAction = useCallback(
    (nodeId: string, action: ContextMenuAction) => {
      if (findNodeById(nodeId) === undefined) return;
      switch (action) {
        case CONTEXT_ACTION.ENTER: enterSubtree(nodeId); break;
        case CONTEXT_ACTION.EDIT: onEdit(nodeId); break;
        case CONTEXT_ACTION.RENAME: setEditingNodeId(nodeId); break;
        case CONTEXT_ACTION.CUT: setClipboard({ operation: CLIPBOARD_OP.CUT, nodeIds: [nodeId] }); break;
        case CONTEXT_ACTION.COPY: onCopy([nodeId]); break;
        case CONTEXT_ACTION.PASTE: if (clipboard !== null) onPaste(nodeId); break;
        case CONTEXT_ACTION.COLLAPSE: case CONTEXT_ACTION.EXPAND: toggleCollapsed(nodeId); break;
        case CONTEXT_ACTION.NEW_FLOW: onNewFlow(nodeId); break;
        case CONTEXT_ACTION.CONVERT_TO_FLOW: onConvertToFlow(nodeId); break;
        case CONTEXT_ACTION.START_FLOW: onStartFlow(nodeId); break;
        case CONTEXT_ACTION.ARCHIVE: onToggleArchive(nodeId); break;
        case CONTEXT_ACTION.DELETE: onDelete([nodeId]); break;
      }
    },
    [findNodeById, enterSubtree, setEditingNodeId, setClipboard, clipboard, onCopy, onPaste, toggleCollapsed, onDelete, onNewFlow, onConvertToFlow, onStartFlow, onToggleArchive, onEdit],
  );

  return { onContextAction };
}
