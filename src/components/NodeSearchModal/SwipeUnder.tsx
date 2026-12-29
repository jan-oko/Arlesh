import { useTranslation } from "react-i18next";
import NodeIcon from "@/components/NodeIcon/NodeIcon";
import { useStatusLabel } from "@/hooks/use-status-label";
import { stepPreview } from "@/utils/step-preview";
import { SWIPE_MIN_PX } from "@/utils/touch/gestures";
import { isNodeBlocked } from "@/utils/tree-layout";
import type { MindmapNode } from "@/utils/tree-layout";
import styles from "./TouchResultList.module.css";

const ICON_R = 9;

interface Props {
  node: MindmapNode;
  /** How far the row has moved: right is the status step, left the card. */
  dx: number;
}

/** What shows under a result as it is swiped: what letting go past the threshold does. */
export default function SwipeUnder({ node, dx }: Props) {
  const { t } = useTranslation("touch");
  const past = Math.abs(dx) >= SWIPE_MIN_PX;
  const className = `${styles.under}${past ? ` ${styles.past}` : ""}${dx < 0 ? ` ${styles.atRight}` : ""}`;
  return (
    <div className={className} data-swipe-under={dx > 0 ? "step" : "card"}>
      {dx > 0 ? <NextStatus node={node} /> : <span dir="auto">{t("searchSwipeShowCard")}</span>}
    </div>
  );
}

/** The status a step would leave, as its glyph and name; nothing for a node that takes no step. */
function NextStatus({ node }: { node: MindmapNode }) {
  const { t } = useTranslation("touch");
  const statusLabel = useStatusLabel();
  const preview = stepPreview(node);
  if (preview.kind === "none") return null;
  const shown = preview.kind === "lands" ? preview.node : node;
  return (
    <>
      <svg width={ICON_R * 2} height={ICON_R * 2} viewBox={`0 0 ${ICON_R * 2} ${ICON_R * 2}`} aria-hidden="true">
        <NodeIcon
          kind={shown.kind} status={shown.status} verdict={shown.verdict} expired={shown.expired === true}
          isBlocked={isNodeBlocked(shown)} isHabit={shown.flow?.isHabit === true}
          cx={ICON_R} cy={ICON_R} r={ICON_R * 0.9} color="currentColor" opacity={1}
        />
      </svg>
      <span dir="auto">{preview.kind === "blocked" ? t("searchSwipeBlocked") : statusLabel(shown)}</span>
    </>
  );
}
