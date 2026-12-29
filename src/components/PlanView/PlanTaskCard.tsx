import { useDrawnNode } from "@/hooks/use-drawn-node";
import { Fragment, useId } from "react";
import type { CSSProperties, DragEvent, MouseEvent } from "react";
import { useTranslation } from "react-i18next";
import type { TaskListRow } from "@/utils/list-filter";
import { deriveStatusIndicators } from "@/utils/node-status-indicators";
import { aspectWashStyle } from "@/utils/node-visuals";
import { isRtlText } from "@/utils/text-direction";
import TaskIcon from "@/components/NodeIcon/TaskIcon";
import TaskRowBadges from "@/components/ListView/TaskRowBadges";
import OverdueNote from "@/components/OverdueNote/OverdueNote";
import { isOverdue } from "@/utils/overdue";
import styles from "./PlanTaskCard.module.css";
import PendingMark from "@/components/PendingMark/PendingMark";

const ICON_R = 9;
const PATH_SEPARATOR = " › ";

/** Which modifiers a click carried — a bare click, a range, or a toggle. */
export interface SelectModifiers {
  shift: boolean;
  ctrl: boolean;
}

interface Props {
  row: TaskListRow;
  isSelected: boolean;
  /**
   * Which way this card moves: into the scope, out of it, or — with the pane split into subscopes
   * — nowhere, because planning into the whole while looking at its parts is the move the split
   * exists to replace. `null` draws no button rather than one that refuses.
   */
  direction: "in" | "out" | null;
  /**
   * Whether the card says where it lives. Off while the pane is grouped by path: the header above
   * the run already names the chain, and a card repeating it under a header that just said it was
   * the duplication that made the line too narrow to read in the first place.
   */
  showPath: boolean;
  onSelect: (nodeId: string, modifiers: SelectModifiers) => void;
  onMove: (row: TaskListRow) => void;
  onOpenEditor: (nodeId: string) => void;
  /** Whether the browser may drag the card natively; a touch-only device drags with the finger. */
  nativeDrag: boolean;
  onDragStart: (event: DragEvent<HTMLElement>, nodeId: string) => void;
}

/**
 * One task in a triage pane: where it lives, what it is called, the badges its node carries on the
 * Mindmap, and — where there is one — the button that moves it across.
 *
 * It borrows the List View's badge row rather than restating it — the same derivation, the same
 * glyphs, the same tooltips — so a task reads the same whichever surface you meet it on.
 *
 * **Clicking is selecting**, and `Shift` and `Ctrl` mean here what they mean in every list: a range
 * from the anchor, and one row added or removed. Dragging a card that is already selected drags the
 * whole selection, so the pointer and the keyboard are always talking about the same rows.
 */
export default function PlanTaskCard({
  row, isSelected, direction, showPath, onSelect, onMove, onOpenEditor, nativeDrag, onDragStart,
}: Props) {
  const { t } = useTranslation("planView");
  const node = useDrawnNode(row.node);
  const overdueNoteId = useId();
  const overdue = isOverdue(node);
  const indicators = deriveStatusIndicators(node);
  // Washed in its aspect's colour, flat — the same wash a List View row and a Steps card take, so a
  // Task reads as the same part of the board on every surface. `node.color` is the aspect's,
  // propagated on load.
  const cardStyle: CSSProperties & Record<`--${string}`, string> = { ...aspectWashStyle(node.color) };
  const moveLabel = direction === "in" ? t("planInto") : t("unplan");

  // `Ctrl` is read together with `Meta` because that is how every other modifier-click in the app
  // reads it; the app runs on Linux, where `Ctrl` is the one that gets pressed.
  function select(event: MouseEvent): void {
    onSelect(node.id, { shift: event.shiftKey, ctrl: event.ctrlKey || event.metaKey });
  }

  return (
    <div
      className={`${styles.card}${overdue ? ` ${styles.cardOverdue}` : ""}${isSelected ? ` ${styles.cardSelected}` : ""}`}
      data-plan-card-id={node.id}
      data-cutout-row=""
      aria-describedby={overdue ? overdueNoteId : undefined}
      style={cardStyle}
      draggable={nativeDrag}
      onDragStart={(event) => onDragStart(event, node.id)}
      onClick={select}
      onDoubleClick={() => onOpenEditor(node.id)}
    >
      {overdue && <OverdueNote id={overdueNoteId} />}
      <span className={styles.glyph} aria-hidden="true">
        <svg width={ICON_R * 2} height={ICON_R * 2} viewBox={`0 0 ${ICON_R * 2} ${ICON_R * 2}`}>
          <TaskIcon
            cx={ICON_R} cy={ICON_R} r={ICON_R * 0.9} color="var(--text-primary)" opacity={1}
            status={node.status} isBlocked={row.isBlocked} compound={node.compound === true}
          />
        </svg>
      </span>
      <span className={styles.body}>
        {/* Root → leaf reads left to right whatever the titles are written in: the line is LTR and
            each title is isolated. `›` is Bidi-mirrored, and left between two right-to-left titles
            it took their direction and was drawn as `‹`. Isolated, a Hebrew title still reads
            right to left inside itself, and the separators stay the line's own. */}
        {showPath && row.ancestors.length > 0 && (
          <span className={styles.path} dir="ltr">
            {row.ancestors.map((ancestor, index) => (
              <Fragment key={ancestor.id}>
                {index > 0 && PATH_SEPARATOR}
                <bdi>{ancestor.title}</bdi>
              </Fragment>
            ))}
          </span>
        )}
        <span className={styles.title} dir={isRtlText(node.title) ? "rtl" : "ltr"}>{node.title}</span>
      </span>
      <PendingMark rowId={node.rowId} placement="corner" />
      <TaskRowBadges node={node} indicators={indicators} />
      {direction !== null && (
        <button
          type="button"
          className={styles.move}
        data-gesture-skip=""
          title={moveLabel}
          aria-label={moveLabel}
          onClick={(event) => { event.stopPropagation(); onMove(row); }}
        >
          {direction === "in" ? "→" : "←"}
        </button>
      )}
    </div>
  );
}
