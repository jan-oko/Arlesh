import { useDrawnNode } from "@/hooks/use-drawn-node";
import type { CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import type { ExpectationListRow } from "@/utils/list-filter";
import { deriveStatusIndicators } from "@/utils/node-status-indicators";
import { aspectWashStyle } from "@/utils/node-visuals";
import ExpectationIcon from "@/components/NodeIcon/ExpectationIcon";
import TaskRowBadges from "./TaskRowBadges";
import taskStyles from "./TaskRow.module.css";
import PendingMark from "@/components/PendingMark/PendingMark";

const ICON_R = 10;

interface Props {
  row: ExpectationListRow;
  /** Indentation, when drawn among the task rows; 0 in the band. */
  visibleDepth?: number;
  isSelected: boolean;
  /** Kept only by the focus exemption — the selected row your own edit stopped matching. Dimmed. */
  isFocusExempt?: boolean;
  onSelect: (nodeId: string) => void;
  /** Releases the wait, or takes a release back. */
  onToggleRelease: (nodeId: string) => void;
  onOpenEditor: (nodeId: string) => void;
  /** The row's context menu, on a right-click or a long-press. */
  onContextMenu?: (nodeId: string, x: number, y: number) => void;
}

/**
 * One Expectation — a wait — in its band or among the task rows, drawn and worked like a task row:
 * the node's own glyph is the status control, and a click on it releases the wait (or takes the
 * release back), as Enter and `L` do. A delegated Task's wait refuses that out loud: only the Task
 * being done releases it.
 */
export default function ExpectationRow({
  row, visibleDepth = 0, isSelected, isFocusExempt = false, onSelect, onToggleRelease, onOpenEditor, onContextMenu,
}: Props) {
  const { t } = useTranslation("listView");
  const node = useDrawnNode(row.node);
  // Washed in its aspect's colour, exactly as a Task row is — see `TaskRow`.
  const cardStyle: CSSProperties & Record<`--${string}`, string | number> = {
    ...aspectWashStyle(node.color),
    "--row-depth": visibleDepth,
  };


  return (
    <div
      className={`${taskStyles.card}${isSelected ? ` ${taskStyles.cardSelected}` : ""}${isFocusExempt ? ` ${taskStyles.cardFocusExempt}` : ""}`}
      data-row-id={node.id}
      style={cardStyle}
      onClick={() => onSelect(node.id)}
      onDoubleClick={() => onOpenEditor(node.id)}
      onContextMenu={onContextMenu === undefined ? undefined : (e) => { e.preventDefault(); onContextMenu(node.id, e.clientX, e.clientY); }}
    >
      <button
        type="button"
        className={taskStyles.statusButton}
        data-gesture-skip=""
        aria-label={t("releaseToggle")}
        onClick={(e) => { e.stopPropagation(); onSelect(node.id); onToggleRelease(node.id); }}
        onDoubleClick={(e) => e.stopPropagation()}
      >
        <svg width={ICON_R * 2} height={ICON_R * 2} viewBox={`0 0 ${ICON_R * 2} ${ICON_R * 2}`} aria-hidden="true">
          <ExpectationIcon
            cx={ICON_R} cy={ICON_R} r={ICON_R * 0.9} color="var(--text-primary)" opacity={1}
            status={node.status}
          />
        </svg>
      </button>
      <div className={taskStyles.main}>
        <div className={taskStyles.titleRow}>
          <button type="button" className={taskStyles.title} onClick={() => onOpenEditor(node.id)}>
            {node.title}
          </button>
          <TaskRowBadges node={node} indicators={deriveStatusIndicators(node)}>
            <PendingMark rowId={node.rowId} placement="end" />
          </TaskRowBadges>
        </div>
      </div>
    </div>
  );
}
