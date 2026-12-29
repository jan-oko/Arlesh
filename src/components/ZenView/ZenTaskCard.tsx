import { useDrawnNode } from "@/hooks/use-drawn-node";
import { useEffect, useId, useRef } from "react";
import NodePath from "@/components/NodePath/NodePath";
import type { CSSProperties } from "react";
import type { TaskListRow } from "@/utils/list-filter";
import { deriveStatusIndicators } from "@/utils/node-status-indicators";
import { aspectWashStyle } from "@/utils/node-visuals";
import type { ZenTextSize } from "@/utils/zen-grid";
import { useInputCapture } from "@/hooks/use-input-capture";
import TaskRowBadges from "@/components/ListView/TaskRowBadges";
import StatusStepButton from "@/components/StatusStepButton/StatusStepButton";
import TaskIcon from "@/components/NodeIcon/TaskIcon";
import { AGENTIC_STATUS, TASK_STATUS, isReview, taskStatusOf } from "@/utils/status-mapping";
import OpenWaits from "@/components/AnswerField/OpenWaits";
import type { AnswerActions } from "@/hooks/use-answer-drafts";
import { useTranslation } from "react-i18next";
import OverdueNote from "@/components/OverdueNote/OverdueNote";
import { isOverdue } from "@/utils/overdue";
import styles from "./ZenTaskCard.module.css";
import PendingMark from "@/components/PendingMark/PendingMark";

/** The status glyph's own box: TaskIcon draws in a square this wide; the badge row's CSS scales it. */
const ICON_BOX = 24;

interface Props {
  row: Pick<TaskListRow, "node" | "ancestors">;
  /** Set for a blocked Task: its glyph reads blocked, and the line says why. The Zen grid, which
   * holds only work under way, gives none. */
  blockedReason?: string | undefined;
  /** The screen corners this card touches (`zenCardCorners`), for Full screen to round them. */
  corners: string;
  width: number;
  /** The card's height, or `null` when it is as tall as its content (the phone layout). */
  height: number | null;
  text: ZenTextSize;
  showBadges: boolean;
  /** Whether an Overdue card draws its amber border — the Zen setting. Its description says Overdue
   * either way. */
  showOverdueBorder: boolean;
  isSelected: boolean;
  /** Held on screen only because it is selected: the filter would have dropped it. Dimmed. */
  isFocusExempt: boolean;
  isEditingTitle: boolean;
  onSelect: (nodeId: string) => void;
  onOpenEditor: (nodeId: string) => void;
  onCommitTitle: (nodeId: string, title: string) => void;
  onCancelTitleEdit: () => void;
  /** A tap on the status icon steps the status, as the cycle key does. */
  onCycleStatus: (nodeId: string) => void;
  /** On a **Review** card: answers one of the agent's open waits, from the card. */
  answers?: AnswerActions | undefined;
}

/**
 * One Task in the Zen View's grid: its title, large; the path to it, small, beneath; and — when the
 * card is tall enough and the setting allows — the badge row every other view draws, from the same
 * component. Washed in its aspect's colour like a List row or a Steps card.
 *
 * The three are **centred** on the card, across and down, and scale together: the path and the
 * badges keep to the title's proportions (see `zenTextSize`). The title is `dir="auto"`, so a Hebrew
 * title reads right to left; the path line is left to right with each title isolated — the Plan
 * View's rule — because `›` is mirrored between two right-to-left titles otherwise. Centred, both
 * sit under the title whatever its direction.
 *
 * A click selects, a double click opens the editor; a tap on the status icon steps the status (the
 * cycle key's action) and does neither. On the phone the card is as tall as its content. `R` swaps the title for an inline input, as a List row does. A **Review** card — an
 * Agentic Task whose agent has a question or review open — draws the question with a field to answer it in,
 * and its Review glyph whether or not badges are shown.
 */
export default function ZenTaskCard({
  row, corners, width, height, text, showBadges, showOverdueBorder, isSelected, isFocusExempt, isEditingTitle,
  onSelect, onOpenEditor, onCommitTitle, onCancelTitleEdit, onCycleStatus, answers, blockedReason,
}: Props) {
  useInputCapture(isEditingTitle);
  const inputRef = useRef<HTMLInputElement>(null);
  const { t } = useTranslation(["status", "listView"]);
  const overdueNoteId = useId();
  const node = useDrawnNode(row.node);
  const overdue = isOverdue(node);
  // The grid is work under way — In Progress, or an Agentic Task's Doing — so only a card that is
  // something else says its status: Started, Review (always, with a glyph of its own), On Agent
  // while it is shown, or a card the focus exemption holds after your own edit made it To Do or
  // Done.
  const taskStatus = taskStatusOf(node);
  const status = taskStatus.status;
  // On the phone the icon is always there: it is the tap target that steps the status, and a
  // card with no icon would have nothing to tap.
  const fitsContent = height === null;
  const showsStatusIcon = fitsContent || (status !== TASK_STATUS.IN_PROGRESS && status !== AGENTIC_STATUS.DOING);
  const review = isReview(taskStatus);
  const statusLabel = taskStatus.kind === "agentic" ? t(`agentic.${taskStatus.status}`) : t(`task.${taskStatus.status}`);

  useEffect(() => {
    if (!isEditingTitle) return;
    inputRef.current?.focus();
    inputRef.current?.select();
  }, [isEditingTitle]);

  const cardStyle: CSSProperties & Record<`--${string}`, string | number> = {
    ...aspectWashStyle(node.color),
    width,
    // As tall as the content when no height is given, with the title unclamped.
    ...(height === null ? {} : { height }),
    "--zen-title-size": `${text.title}px`,
    "--zen-path-size": `${text.path}px`,
    "--zen-badge-size": `${text.badge}px`,
    "--zen-padding": `${text.padding}px`,
    "--zen-title-lines": height === null ? "none" : text.titleLines,
  };

  return (
    <div
      className={`${styles.card}${overdue && showOverdueBorder ? ` ${styles.cardOverdue}` : ""}${isSelected ? ` ${styles.cardSelected}` : ""}${isFocusExempt ? ` ${styles.cardFocusExempt}` : ""}${fitsContent ? ` ${styles.cardFits}` : ""}`}
      data-row-id={node.id}
      aria-describedby={overdue ? overdueNoteId : undefined}
      data-zen-card="task"
      data-zen-corners={corners === "" ? undefined : corners}
      aria-current={isSelected ? "true" : undefined}
      style={cardStyle}
      title={node.title}
      onClick={() => onSelect(node.id)}
      onDoubleClick={() => onOpenEditor(node.id)}
    >
      {overdue && <OverdueNote id={overdueNoteId} />}
      <PendingMark rowId={node.rowId} placement="corner" />
      {isEditingTitle ? (
        <input
          ref={inputRef}
          type="text"
          dir="auto"
          className={styles.titleInput}
          defaultValue={node.title}
          onClick={(event) => event.stopPropagation()}
          onKeyDown={(event) => {
            if (event.key === "Enter") { event.preventDefault(); onCommitTitle(node.id, event.currentTarget.value); }
            if (event.key === "Escape") { event.stopPropagation(); onCancelTitleEdit(); }
          }}
          onBlur={(event) => onCommitTitle(node.id, event.currentTarget.value)}
        />
      ) : (
        <span className={styles.title} dir="auto">{node.title}</span>
      )}
      <NodePath titles={row.ancestors.map((ancestor) => ancestor.title)} className={styles.path} />
      {blockedReason !== undefined && <span className={styles.path} dir="auto">{blockedReason}</span>}
      {review && answers !== undefined && <OpenWaits task={node} actions={answers} compact />}
      {(showBadges || review || fitsContent) && (
        <span className={styles.badges}>
          {showsStatusIcon && (
            <StatusStepButton label={t("listView:cycleStatus")} onStep={() => { onSelect(node.id); onCycleStatus(node.id); }}>
              <svg
                className={styles.statusIcon}
                data-zen-status-icon={status}
                viewBox={`0 0 ${ICON_BOX} ${ICON_BOX}`}
                role="img"
                aria-label={statusLabel}
              >
                <TaskIcon
                  cx={ICON_BOX / 2} cy={ICON_BOX / 2} r={ICON_BOX * 0.45}
                  color="var(--card-text-strong)" opacity={1} status={status} isBlocked={blockedReason !== undefined}
                  compound={node.compound === true}
                />
              </svg>
            </StatusStepButton>
          )}
          {showBadges && <TaskRowBadges node={node} indicators={deriveStatusIndicators(node)} />}
        </span>
      )}
    </div>
  );
}
