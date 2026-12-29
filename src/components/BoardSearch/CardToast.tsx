import { useDrawnNode } from "@/hooks/use-drawn-node";
import { useEffect } from "react";
import type { CSSProperties } from "react";
import { createPortal } from "react-dom";
import { useStatusLabel } from "@/hooks/use-status-label";
import { deriveStatusIndicators } from "@/utils/node-status-indicators";
import { aspectWashStyle } from "@/utils/node-visuals";
import { isNodeBlocked } from "@/utils/tree-layout";
import type { MindmapNode } from "@/utils/tree-layout";
import { toastStack } from "@/utils/toast-stack";
import NodeIcon from "@/components/NodeIcon/NodeIcon";
import TaskRowBadges from "@/components/ListView/TaskRowBadges";
import statusToast from "@/components/StatusToast/StatusToast.module.css";
import styles from "./CardToast.module.css";
import PendingMark from "@/components/PendingMark/PendingMark";

/** How long the card stays up. */
const CARD_TOAST_MS = 2500;

const ICON_R = 10;

interface Props {
  node: MindmapNode;
  onDismiss: () => void;
}

/** The node in its new state, small: glyph, title, status and badges, in the toast spot. */
export default function CardToast({ node: held, onDismiss }: Props) {
  const node = useDrawnNode(held);
  const statusLabel = useStatusLabel();
  useEffect(() => {
    const timer = setTimeout(onDismiss, CARD_TOAST_MS);
    return () => clearTimeout(timer);
  }, [onDismiss]);

  const style: CSSProperties & Record<`--${string}`, string> = { ...aspectWashStyle(node.color) };

  return createPortal(
    <div className={styles.card} style={style} role="status" data-card-toast={node.id}>
      <svg className={styles.glyph} width={ICON_R * 2} height={ICON_R * 2} viewBox={`0 0 ${ICON_R * 2} ${ICON_R * 2}`} aria-hidden="true">
        <NodeIcon
          kind={node.kind} status={node.status} verdict={node.verdict} expired={node.expired === true}
          isBlocked={isNodeBlocked(node)} isHabit={node.flow?.isHabit === true} compound={node.compound === true}
          cx={ICON_R} cy={ICON_R} r={ICON_R * 0.9} color="var(--card-text-strong)" opacity={1}
        />
      </svg>
      <span className={styles.title} dir="auto">{node.title}</span>
      <PendingMark rowId={node.rowId} placement="corner" />
      <span className={styles.status}>{statusLabel(node)}</span>
      <TaskRowBadges node={node} indicators={deriveStatusIndicators(node)} />
    </div>,
    toastStack(statusToast.stack ?? ""),
  );
}
