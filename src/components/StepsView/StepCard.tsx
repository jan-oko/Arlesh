import { useDrawnNode } from "@/hooks/use-drawn-node";
import type { ClipboardOperation } from "@/stores/use-clipboard-store";
import { useEffect, useId, useRef } from "react";
import type { CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import type { MindmapNode } from "@/utils/tree-layout";
import { isDrawnAsHabit, isNodeBlocked } from "@/utils/tree-layout";
import { deriveStatusIndicators } from "@/utils/node-status-indicators";
import { DIMMED_OPACITY, aspectWashStyle } from "@/utils/node-visuals";
import {
  bulletCapacity, cardDrawsGlyph, cardWritesKind, infoBullets, infoChildTitles, stepCardFields, type StepChildCounts,
} from "@/utils/steps-card";
import { isRtlText } from "@/utils/text-direction";
import { useInputCapture } from "@/hooks/use-input-capture";
import NodeGlyph from "@/components/NodeIcon/NodeGlyph";
import { glyphHeight } from "@/components/NodeIcon/flow-mark";
import TaskRowBadges from "@/components/ListView/TaskRowBadges";
import StatusStepButton from "@/components/StatusStepButton/StatusStepButton";
import OverdueNote from "@/components/OverdueNote/OverdueNote";
import { isOverdue } from "@/utils/overdue";
import StepCardFields from "./StepCardFields";
import NodePath from "@/components/NodePath/NodePath";
import styles from "./StepCard.module.css";
import PendingMark from "@/components/PendingMark/PendingMark";

const ICON_R = 9;

/** The kinds whose glyph is a status the cycle steps; a Commitment's verdict has its own writer. */
const STEPPABLE_KINDS: ReadonlySet<string> = new Set(["task", "goal", "expectation"]);

interface Props {
  /** The node this card stands for, or `null` for the board's own header card at the true root. */
  node: MindmapNode | null;
  /** The colour of the aspect this card lives under; the fill is mixed from it. `undefined` outside
   * any aspect, which leaves the card the theme's own background. */
  aspectColor: string | undefined;
  /** The card's drawn height in pixels — what decides how many Info bullets fit under its fields. */
  cardHeight: number;
  /** A tap on the glyph steps the node's status; absent, the glyph is only a picture. */
  onStepStatus?: (nodeId: string) => void;
  /** Whether this is the card for the Step you are standing on, drawn above its children. */
  isHeader: boolean;
  isSelected: boolean;
  /** Cut or copied, or beneath such a node: a dashed outline, and for a cut faded too. */
  mark?: ClipboardOperation | null;
  /** What descending will show, against what the board holds — `null` on a card that holds none. */
  counts: StepChildCounts | null;
  onSelect: () => void;
  onDescend: () => void;
  /** Absent, the card draws no editor button: the node has no editor. */
  onOpenEditor?: (() => void) | undefined;
  /** The ancestors' titles, outermost first — for a card shown away from its Step. */
  path?: readonly string[] | undefined;
  /** Whether the title is open for naming — a card just created, as on the other views. */
  isEditingTitle: boolean;
  onCommitTitle: (title: string) => void;
  onCancelTitleEdit: () => void;
}

/**
 * One card on a Step: the node's glyph, its title, the badges it carries on the Mindmap, the fields
 * you would open the editor to read, its first Info notes, and how many children it holds.
 *
 * **The fill is the node's aspect** — a low-chroma surface mixed from its colour, not the colour
 * itself. That distinction is the whole of what makes it legible: painting the colour on directly
 * is what drew an Aspect's own card at full strength with body text over it. See the stylesheet for
 * the guarantee the mix gives. There is no separate edge bar any more; the card is the signal.
 *
 * **The header card reads as visibly different from a child card**, and it has to: it is the first
 * cell of the same arrow grid, so `↑` from the top row changes *what you are standing on* rather
 * than *what you are choosing*. Its **full width** against a row of fixed-width cards is what says
 * so, with no accent border or label needed to spell it out.
 *
 * **At the true root the header card is the board, and says only its name.** There is no node
 * behind it, so there is nothing true to put under the title — a strapline explaining that would be
 * chrome, and a child count there is the one number on the board nobody is deciding anything from.
 * The *behaviour* is unchanged: every gesture that would act on a node is refused out loud there.
 *
 * Badges and glyph are **reused, not re-derived**: `deriveStatusIndicators` and `NodeIcon` are the
 * shared ones (the latter through `NodeGlyph`), so a node's state reads the same whichever surface
 * you meet it on — which is what lets the fill spend itself on where the node lives instead.
 */
export default function StepCard({
  node: held, aspectColor, cardHeight, onStepStatus, isHeader, isSelected, mark = null, counts, onSelect, onDescend, onOpenEditor,
  isEditingTitle, onCommitTitle, onCancelTitleEdit, path = [],
}: Props) {
  const node = useDrawnNode(held ?? undefined) ?? null;
  const { t } = useTranslation(["stepsView", "nodeKinds", "listView"]);
  // The title input holds the keyboard while it is open, as the List View's and the Mindmap's do.
  useInputCapture(isEditingTitle);
  const inputRef = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (!isEditingTitle) return;
    inputRef.current?.focus();
    inputRef.current?.select();
  }, [isEditingTitle]);

  const overdueNoteId = useId();
  const overdue = node !== null && isOverdue(node);
  const className = [
    styles.card,
    isHeader ? styles.header : styles.child,
    overdue ? styles.overdue : "",
    isSelected ? styles.selected : "",
    mark === null ? "" : styles.marked,
  ].filter((name) => name !== "").join(" ");

  if (node === null) {
    return (
      <div
        className={`${className} ${styles.board}`}
        data-step-card="board"
        data-cutout-row=""
        aria-current={isSelected ? "true" : undefined}
        onClick={onSelect}
      >
        <span className={styles.boardTitle}>{t("stepsView:boardTitle")}</span>
      </div>
    );
  }

  const indicators = deriveStatusIndicators(node);
  const fields = stepCardFields(node);
  // The Info children the bullets are the titles of, in the same order.
  const notes = node.children.filter((child) => child.kind === "info");
  // A Flow item's stacked icons make the title row taller, which the notes give up.
  const glyphRise = glyphHeight(node.kind, ICON_R) - 2 * ICON_R;
  const bullets = infoBullets(infoChildTitles(node), bulletCapacity(cardHeight - glyphRise, fields.length));
  const cardStyle: CSSProperties & Record<`--${string}`, string | number> = {
    ...aspectWashStyle(aspectColor),
    opacity: node.archived === true || mark === "cut" ? DIMMED_OPACITY : 1,
  };
  const steppable = onStepStatus !== undefined && STEPPABLE_KINDS.has(node.kind);

  const glyph = (
    <NodeGlyph
      halfSize={ICON_R}
      kind={node.kind} status={node.status} verdict={node.verdict}
      expired={node.expired === true}
      isBlocked={isNodeBlocked(node)}
      isHabit={isDrawnAsHabit(node)} compound={node.compound === true}
      // The card's muted colour, not the full text colour: a solid glyph at full strength
      // was half of what made the top line read as a band over the card.
      color="var(--card-text-muted)"
    />
  );

  return (
    <div
      className={className}
      style={cardStyle}
      data-step-card={node.id}
      aria-current={isSelected ? "true" : undefined}
      aria-describedby={overdue ? overdueNoteId : undefined}
      // A folded run of Habit history names its day span here, as its Mindmap node does.
      title={node.habitGroup?.spanLabel}
      onClick={onSelect}
      // Double-click descends rather than opening the editor, which is the one place this view
      // departs from the Mindmap: descending is the gesture Steps exists for, and the editor is one
      // key away on `E`. Inspecting and descending stay different gestures either way.
      onDoubleClick={onDescend}
    >
      {overdue && <OverdueNote id={overdueNoteId} />}
      <span className={styles.top}>
        {/* No slot for a kind with no glyph — an Aspect — or its title starts after an empty gap. */}
        {cardDrawsGlyph(node.kind) && (steppable ? (
          <StatusStepButton label={t("listView:cycleStatus")} onStep={() => { onSelect(); onStepStatus?.(node.id); }}>
            {glyph}
          </StatusStepButton>
        ) : (
          <span className={styles.glyph} aria-hidden="true">{glyph}</span>
        ))}
        {isEditingTitle ? (
          <input
            ref={inputRef}
            type="text"
            className={styles.titleInput}
            defaultValue={node.title}
            aria-label={t("stepsView:titleLabel")}
            onClick={(event) => event.stopPropagation()}
            onDoubleClick={(event) => event.stopPropagation()}
            onKeyDown={(event) => {
              if (event.key === "Enter") { event.preventDefault(); onCommitTitle(event.currentTarget.value); }
              if (event.key === "Escape") { event.stopPropagation(); onCancelTitleEdit(); }
            }}
            onBlur={(event) => onCommitTitle(event.currentTarget.value)}
          />
        ) : (
          <span className={styles.title} dir={isRtlText(node.title) ? "rtl" : "ltr"}>{node.title}</span>
        )}
        <PendingMark rowId={node.rowId} placement="corner" />
      </span>

      <NodePath titles={path} className={styles.path} />
      {/* The kind in words only where the glyph cannot say it. */}
      {cardWritesKind(node.kind) && <span className={styles.kind}>{t(`nodeKinds:${node.kind}`)}</span>}
      <TaskRowBadges node={node} indicators={indicators} />
      <StepCardFields node={node} fields={fields} />

      {(bullets.shown.length > 0 || bullets.more > 0) && (
        <ul className={styles.notes}>
          {bullets.shown.map((title, index) => (
            <li key={`${index}-${title}`} className={styles.note}>
              {title}
              <PendingMark rowId={notes[index]?.rowId} placement="bullet" />
            </li>
          ))}
          {bullets.more > 0 && (
            <li className={`${styles.note} ${styles.noteMore}`}>
              {t("stepsView:moreNotes", { count: bullets.more })}
            </li>
          )}
        </ul>
      )}

      <span className={styles.footer}>
        {counts !== null && (
          <span className={styles.count}>
            {counts.total === 0
              ? t("stepsView:childCountEmpty")
              : t("stepsView:childCount", { matching: counts.matching, total: counts.total })}
          </span>
        )}
        {onOpenEditor !== undefined && (
          <button
            type="button"
            className={styles.editBtn}
          data-gesture-skip=""
            title={t("stepsView:openEditor")}
            aria-label={t("stepsView:openEditor")}
            onClick={(event) => { event.stopPropagation(); onOpenEditor(); }}
          >
            {"✎"}
          </button>
        )}
      </span>
    </div>
  );
}
