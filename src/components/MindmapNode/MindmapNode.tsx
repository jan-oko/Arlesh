import { useDrawnNode } from "@/hooks/use-drawn-node";
import type { ClipboardOperation } from "@/stores/use-clipboard-store";
import { useCallback, useId, useState } from "react";
import { createPortal } from "react-dom";
import type { MindmapNode as MindmapNodeData, NodeKind, Position } from "@/utils/tree-layout";
import { isRtlText } from "@/utils/text-direction";
import { computeNodeDimensions, computeEditHeight } from "@/utils/node-meta";
import { computeNodeAppearance, DIMMED_OPACITY, nodeStrokeColor } from "@/utils/node-visuals";
import { deriveStatusIndicators } from "@/utils/node-status-indicators";
import NodeContextMenu from "@/components/NodeContextMenu/NodeContextMenu";
import { archiveOfferFor } from "@/utils/hand-archive";
import type { ContextMenuAction } from "@/components/NodeContextMenu/context-action";
import StatusIconRow from "@/components/StatusIcons/StatusIconRow";
import NodeRect from "./NodeRect";
import NodeLabel from "./NodeLabel";
import { useTranslation } from "react-i18next";
import { isTaskStaged, openWaits } from "@/utils/open-question";
import OverdueNote from "@/components/OverdueNote/OverdueNote";
import PendingMark from "@/components/PendingMark/PendingMark";

interface Props {
  node: MindmapNodeData;
  /** Kind of this node's parent (null at the root), for the context menu's flow-placement check. */
  parentKind: NodeKind | null;
  position: Position;
  isSelected: boolean;
  /** On screen only because it is focused: the filter would have dropped it, so it renders dimmed. */
  isFocusExempt: boolean;
  /** Cut or copied, or beneath such a node: a dashed outline, and for a cut faded too. */
  mark?: ClipboardOperation | null;
  isCollapsed: boolean;
  isDragTarget: boolean;
  isDragSource?: boolean;
  hasClipboard: boolean;
  isEditing: boolean;
  onSelect: (id: string) => void;
  onCtrlClick?: (id: string) => void;
  onShiftClick?: (id: string) => void;
  onDoubleClick: (id: string) => void;
  onCommitEdit: (id: string, title: string) => void;
  onCancelEdit: () => void;
  onContextAction: (nodeId: string, action: ContextMenuAction) => void;
  onDragStart: (id: string, startX: number, startY: number) => void;
  onStatusClick?: (id: string) => void;
}

export default function MindmapNode({ node: held, parentKind, position, isSelected, isFocusExempt, mark = null, isCollapsed, isDragTarget, isDragSource, hasClipboard, isEditing, onSelect, onCtrlClick, onShiftClick, onDoubleClick, onCommitEdit, onCancelEdit, onContextAction, onDragStart, onStatusClick }: Props) {
  const node = useDrawnNode(held);
  const [contextMenu, setContextMenu] = useState<{ x: number; y: number } | null>(null);

  const { width, height, fontSize, iconWidth, lineHeight, lineCount: displayLineCount } = computeNodeDimensions(position.depth, node.title);

  // A drag from the hold that opened the menu closes it: the phone's sheet would cover the drop
  // targets. Set while rendering, as the line count below is.
  if (isDragSource === true && contextMenu !== null) setContextMenu(null);

  // Tracks visual line count during editing so the node rect expands in real time.
  // React's getDerivedStateFromProps pattern: setting state during render is safe when
  // guarded by a changed-value check (no infinite loop, React re-renders once).
  const [editLineCount, setEditLineCount] = useState(displayLineCount);
  const overdueNoteId = useId();
  const [wasEditing, setWasEditing] = useState(isEditing);
  if (isEditing !== wasEditing) {
    setWasEditing(isEditing);
    if (isEditing) setEditLineCount(displayLineCount);
  }
  const activeHeight = isEditing ? computeEditHeight(position.depth, editLineCount) : height;

  const { t: tExpectation } = useTranslation("expectation");
  // The Task says it is staged only when every open wait is (ADR 0021).
  const openWaitsText = [
    ...(isTaskStaged(node) ? [tExpectation("taskStagedTitle")] : []),
    ...openWaits(node).map((wait) => (wait.agentWaiting?.note ? `${wait.title}\n${wait.agentWaiting.note}` : wait.title)),
  ].join("\n\n");

  const iconR = (iconWidth - 8) / 2;
  const { isBlocked, iconColor, iconOpacity, fillColor, fillOpacity, label, textFill, overdue, nodeOpacity } = computeNodeAppearance(node, position.depth);
  // Held on screen by the focus exemption: dimmed like an archived node, so it reads as something the
  // filter no longer wants rather than as an ordinary match. Its status badges already say why.
  // A cut node fades to the same strength and no further: the dashes are what tells it apart.
  // A copied one keeps its colours, since its origin stays.
  const opacity = isFocusExempt || mark === "cut" ? DIMMED_OPACITY : nodeOpacity;
  const isRtl = isRtlText(node.title);
  const iconCx = isRtl ? width - iconWidth / 2 : iconWidth / 2;
  const strokeColor = nodeStrokeColor({ isSelected, isDragTarget, overdue, isMarked: mark !== null });
  // A Commitment — stored or a Habit iteration — has no status to cycle here: its verdict is
  // recorded through the two controls in List View, never through one cycling click.
  // A wait's control releases it (a delegated Task's wait is released by the Task, and refuses out
  // loud); a wait's check task is a Task, whose status marks the check made.
  const canClickStatus =
    onStatusClick !== undefined &&
    node.kind !== "commitment" &&
    (node.kind === "expectation" ||
      ((node.kind === "task" || node.kind === "goal") && !isBlocked && node.virtual !== true));
  // The status-icon row is hidden while editing, when the node grows to fit the textarea.
  const statusIndicators = isEditing ? [] : deriveStatusIndicators(node);

  const handleClick = useCallback((e: React.MouseEvent) => {
    e.stopPropagation();
    if (e.ctrlKey || e.metaKey) {
      onCtrlClick?.(node.id);
    } else if (e.shiftKey) {
      onShiftClick?.(node.id);
    } else {
      onSelect(node.id);
    }
  }, [node.id, onSelect, onCtrlClick, onShiftClick]);
  // A virtual node (a folded run, a wait's check task) is read-only: no edit, drag, or context
  // menu. A Habit occurrence is a row, and takes all three like any other.
  const handleDoubleClick = useCallback((e: React.MouseEvent) => { e.stopPropagation(); if (node.virtual === true) return; onDoubleClick(node.id); }, [node.id, node.virtual, onDoubleClick]);
  const handleContextMenu = useCallback((e: React.MouseEvent) => { e.preventDefault(); e.stopPropagation(); if (node.virtual === true) return; onSelect(node.id); setContextMenu({ x: e.clientX, y: e.clientY }); }, [node.id, node.virtual, onSelect]);
  const handleMouseDown = useCallback((e: React.MouseEvent) => { if (e.button !== 0 || isEditing || node.kind === "aspect" || node.virtual === true) return; onDragStart(node.id, e.clientX, e.clientY); }, [node.id, node.kind, node.virtual, isEditing, onDragStart]);
  // Selects the node and steps its status; the tap does not open the node (a second quick tap too).
  const handleStatusIconClick = useCallback((e: React.MouseEvent) => { e.stopPropagation(); onSelect(node.id); onStatusClick?.(node.id); }, [node.id, onSelect, onStatusClick]);

  return (
    <g
      data-node-id={node.id}
      transform={`translate(${position.x - width / 2}, ${position.y - activeHeight / 2})`}
      role="treeitem"
      aria-selected={isSelected}
      aria-describedby={overdue ? overdueNoteId : undefined}
      onClick={handleClick}
      onDoubleClick={handleDoubleClick}
      onContextMenu={handleContextMenu}
      onMouseDown={handleMouseDown}
      style={{ cursor: "pointer", opacity: isDragSource === true ? 0 : (opacity === 1 ? undefined : opacity), pointerEvents: isDragSource === true ? "none" : undefined }}
    >
      {/* A folded run says what it stands for on the node and *when* in its tooltip: the span is
          what tells this September's history from last September's, and it would not fit. */}
      {node.habitGroup !== undefined && <title>{node.habitGroup.spanLabel}</title>}
      {/* A Task reading Review says what the agent has open for the user: its title and note, on the
          card's hover. Answering is done from the Task's editor (double click). */}
      {openWaitsText !== "" && <title>{openWaitsText}</title>}
      {overdue && <OverdueNote id={overdueNoteId} svg />}
      <NodeRect node={node} width={width} height={activeHeight} iconWidth={iconWidth} iconCx={iconCx} iconCy={activeHeight / 2} iconR={iconR} fillColor={fillColor} fillOpacity={fillOpacity} strokeColor={strokeColor} isSelected={isSelected} isMarked={mark !== null} isCollapsed={isCollapsed} iconColor={iconColor} iconOpacity={iconOpacity} isBlocked={isBlocked} canClickStatus={canClickStatus} isRtl={isRtl} onStatusIconClick={handleStatusIconClick} />
      <NodeLabel node={node} isEditing={isEditing} iconWidth={iconWidth} width={width} height={activeHeight} fontSize={fontSize} lineHeight={lineHeight} displayLineCount={displayLineCount} editLineCount={editLineCount} onEditLineCountChange={setEditLineCount} label={label} textFill={textFill} isRtl={isRtl} onCommitEdit={onCommitEdit} onCancelEdit={onCancelEdit} />
      {/* On the top corner away from the status glyph. */}
      <PendingMark rowId={node.rowId} at={{ x: isRtl ? 0 : width, y: 0 }} />
      {statusIndicators.length > 0 && (
        <StatusIconRow node={node} indicators={statusIndicators} top={activeHeight} />
      )}
      {contextMenu !== null && createPortal(
        <NodeContextMenu x={contextMenu.x} y={contextMenu.y} nodeKind={node.kind} parentKind={parentKind} isCollapsed={isCollapsed} hasClipboard={hasClipboard} archive={archiveOfferFor(node)} onAction={(action) => onContextAction(node.id, action)} onClose={() => setContextMenu(null)} />,
        document.body,
      )}
    </g>
  );
}
