import { useDrawnNode } from "@/hooks/use-drawn-node";
import type { CSSProperties, ReactNode } from "react";
import type { MindmapNode } from "@/utils/tree-layout";
import { deriveStatusIndicators } from "@/utils/node-status-indicators";
import { aspectWashStyle } from "@/utils/node-visuals";
import type { ZenTextSize } from "@/utils/zen-grid";
import NodePath from "@/components/NodePath/NodePath";
import TaskRowBadges from "@/components/ListView/TaskRowBadges";
import StatusStepButton from "@/components/StatusStepButton/StatusStepButton";
import styles from "./ZenTaskCard.module.css";
import PendingMark from "@/components/PendingMark/PendingMark";

/** The glyph's box: the icon draws in a square this wide. */
const ICON_BOX = 24;

interface Props {
  node: MindmapNode;
  /** The ancestors' titles, outermost first. */
  path: readonly string[];
  width: number;
  text: ZenTextSize;
  /** The kind's glyph in a `2 × r` square — the Commitment's verdict or the wait's state. Draw it from
   * the node it is given, never one held outside: a press shows there first. */
  renderGlyph: (node: MindmapNode, r: number) => ReactNode;
  /** A tap on the glyph: judges the Commitment or releases the wait, as `Enter` does. */
  onStep: () => void;
  stepLabel: string;
  onOpenEditor: () => void;
}

/**
 * A Commitment or a wait as a large card: the Zen task card's frame around the glyph the Zen strip
 * draws for it, with the path and the badge row.
 */
export default function ZenJudgedCard({ node: held, path, width, text, renderGlyph, onStep, stepLabel, onOpenEditor }: Props) {
  const node = useDrawnNode(held);
  const style: CSSProperties & Record<`--${string}`, string | number> = {
    ...aspectWashStyle(node.color),
    width,
    "--zen-title-size": `${text.title}px`,
    "--zen-path-size": `${text.path}px`,
    "--zen-badge-size": `${text.badge}px`,
    "--zen-padding": `${text.padding}px`,
    "--zen-title-lines": "none",
  };

  return (
    <div
      className={`${styles.card} ${styles.cardFits}`}
      data-zen-card={node.kind}
      style={style}
      onDoubleClick={onOpenEditor}
    >
      <PendingMark rowId={node.rowId} placement="corner" />
      <span className={styles.title} dir="auto">{node.title}</span>
      <NodePath titles={path} className={styles.path} />
      <span className={styles.badges}>
        <StatusStepButton label={stepLabel} onStep={onStep}>
          <svg className={styles.statusIcon} viewBox={`0 0 ${ICON_BOX} ${ICON_BOX}`} aria-hidden="true">
            {renderGlyph(node, ICON_BOX / 2)}
          </svg>
        </StatusStepButton>
        <TaskRowBadges node={node} indicators={deriveStatusIndicators(node)} />
      </span>
    </div>
  );
}
