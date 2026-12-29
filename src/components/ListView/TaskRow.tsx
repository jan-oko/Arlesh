import { useDrawnNode } from "@/hooks/use-drawn-node";
import { useEffect, useId, useRef } from "react";
import type { CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import type { TaskListRow } from "@/utils/list-filter";
import { deriveStatusIndicators } from "@/utils/node-status-indicators";
import { aspectWashStyle } from "@/utils/node-visuals";
import { useTagNames } from "@/hooks/use-tag-names";
import { useInputCapture } from "@/hooks/use-input-capture";
import TaskIcon from "@/components/NodeIcon/TaskIcon";
import TaskRowBadges from "./TaskRowBadges";
import OpenWaits from "@/components/AnswerField/OpenWaits";
import type { AnswerActions } from "@/hooks/use-answer-drafts";
import { isReview } from "@/utils/status-mapping";
import OverdueNote from "@/components/OverdueNote/OverdueNote";
import { isOverdue } from "@/utils/overdue";
import styles from "./TaskRow.module.css";
import PendingMark from "@/components/PendingMark/PendingMark";

const ICON_R = 10;

interface Props {
  row: TaskListRow;
  visibleDepth: number;
  isSelected: boolean;
  /** In the list only because it is selected: the filter would have dropped it, so it renders dimmed. */
  isFocusExempt: boolean;
  isEditingTitle: boolean;
  /** Whether an Overdue row draws its amber border — the List page's setting. Its description says
   * Overdue either way. */
  showOverdueBorder: boolean;
  onSelect: (nodeId: string) => void;
  onCycleStatus: (nodeId: string) => void;
  onOpenEditor: (nodeId: string) => void;
  onCommitTitle: (nodeId: string, title: string) => void;
  onCancelTitleEdit: () => void;
  onAddTagFilter: (tagId: string) => void;
  /** Opens the row's context menu at the pointer. */
  onContextMenu?: (nodeId: string, x: number, y: number) => void;
  /** On a **Review** row: answers one of the agent's open waits, from the row. */
  answers?: AnswerActions;
}

/** A compact card row for one Task: a status control (mirrors the Mindmap node's own glyph and click
 * behavior), the title (or an inline rename input, keyboard "R"), its status-icon badges, and clickable
 * tag pills (SPEC: clicking one inline adds it as a filter). The card carries no parent label: the
 * path header above the run already names the parent, so a label here only restated it — and a tag
 * is not in that header, which is why the tag pills stay. Clicking anywhere on the card
 * selects it (for keyboard navigation/actions); double-clicking opens the Task editor, same as
 * double-clicking the node on the Mindmap.
 *
 * `visibleDepth` is how many of the task's ancestors are themselves rows above it, and the whole card
 * steps in once per level — the status control, badges and colour move as one object rather than the
 * title drifting away from them. Ancestors the filter hides are named in the path header instead, so
 * a row never indents under something that is not on screen. */
export default function TaskRow({
  row, visibleDepth, isSelected, isFocusExempt, isEditingTitle, showOverdueBorder, onSelect, onCycleStatus, onOpenEditor, onCommitTitle, onCancelTitleEdit,
  onAddTagFilter, onContextMenu, answers,
}: Props) {
  useInputCapture(isEditingTitle);
  const { t } = useTranslation(["listView", "nodeKinds"]);
  const tagNames = useTagNames();
  const inputRef = useRef<HTMLInputElement>(null);
  const overdueNoteId = useId();
  const node = useDrawnNode(row.node);
  const overdue = isOverdue(node);

  // Mirrors the Mindmap node's own gating: a task advances only while unblocked — a Habit
  // occurrence included, since it is a Task like any other.
  const canClickStatus = !row.isBlocked;

  // Washed in its aspect's colour, flat — the same wash a Steps card takes, so a Task reads as the
  // same part of the board on either surface. `node.color` is the aspect's, propagated on load.
  const cardStyle: CSSProperties & Record<`--${string}`, string | number> = {
    ...aspectWashStyle(node.color),
    "--row-depth": visibleDepth,
  };

  useEffect(() => {
    if (!isEditingTitle) return;
    inputRef.current?.focus();
    inputRef.current?.select();
  }, [isEditingTitle]);

  return (
    <div
      className={`${styles.card}${overdue && showOverdueBorder ? ` ${styles.cardOverdue}` : ""}${isSelected ? ` ${styles.cardSelected}` : ""}${isFocusExempt ? ` ${styles.cardFocusExempt}` : ""}`}
      // How the list's scroller finds this row to bring it into view when it becomes the selection.
      data-row-id={node.id}
      data-cutout-row=""
      aria-describedby={overdue ? overdueNoteId : undefined}
      style={cardStyle}
      onClick={() => onSelect(node.id)}
      onDoubleClick={() => onOpenEditor(node.id)}
      onContextMenu={onContextMenu === undefined ? undefined : (e) => { e.preventDefault(); onContextMenu(node.id, e.clientX, e.clientY); }}
    >
      {overdue && <OverdueNote id={overdueNoteId} />}
      <button
        type="button"
        className={styles.statusButton}
        data-gesture-skip=""
        disabled={!canClickStatus}
        aria-label={t("cycleStatus")}
        // A tap on the icon selects the row and steps its status; a second quick tap does not open
        // the editor (docs/spec/touch.md).
        onClick={(e) => { e.stopPropagation(); onSelect(node.id); onCycleStatus(node.id); }}
        onDoubleClick={(e) => e.stopPropagation()}
      >
        <svg width={ICON_R * 2} height={ICON_R * 2} viewBox={`0 0 ${ICON_R * 2} ${ICON_R * 2}`} aria-hidden="true">
          <TaskIcon cx={ICON_R} cy={ICON_R} r={ICON_R * 0.9} color="var(--text-primary)" opacity={1} status={node.status} isBlocked={row.isBlocked} compound={node.compound === true} />
        </svg>
      </button>

      <div className={styles.main}>
        <div className={styles.titleRow}>
          {isEditingTitle ? (
            <input
              ref={inputRef}
              type="text"
              className={styles.titleInput}
              defaultValue={node.title}
              onClick={(e) => e.stopPropagation()}
              onKeyDown={(e) => {
                if (e.key === "Enter") { e.preventDefault(); onCommitTitle(node.id, e.currentTarget.value); }
                if (e.key === "Escape") { e.stopPropagation(); onCancelTitleEdit(); }
              }}
              onBlur={(e) => onCommitTitle(node.id, e.currentTarget.value)}
            />
          ) : (
            <button type="button" className={styles.title} onClick={() => onOpenEditor(node.id)}>
              {node.title}
            </button>
          )}
          <TaskRowBadges node={node} indicators={deriveStatusIndicators(node)}>
            <PendingMark rowId={node.rowId} placement="end" />
          </TaskRowBadges>
        </div>

        {answers !== undefined && isReview(node.taskStatus) && <OpenWaits task={node} actions={answers} compact />}

        {node.tagIds.length > 0 && (
          <div className={styles.metaRow}>
            {node.tagIds.map((tagId) => (
              <button
                key={tagId}
                type="button"
                className={styles.tagPill}
        data-gesture-skip=""
                title={t("filterByTag")}
                onClick={() => onAddTagFilter(tagId)}
              >
                {tagNames.get(tagId) ?? `#${tagId}`}
              </button>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
