import { createPortal } from "react-dom";
import { useStore } from "zustand";
import type { GhostPosition } from "@/components/MindmapView/use-drag";
import { isDrawnAsHabit, type MindmapNode } from "@/utils/tree-layout";
import { computeNodeDimensions } from "@/utils/node-meta";
import { computeNodeAppearance } from "@/utils/node-visuals";
import { isRtlText } from "@/utils/text-direction";
import NodeIcon from "@/components/NodeIcon/NodeIcon";

interface Props {
  node: MindmapNode;
  depth: number;
  /** How many nodes the drag carries; shown from two up. */
  count: number;
  position: GhostPosition;
}

/**
 * Room round the card inside its `svg`, for the count and the shadow: WebKitGTK clips a filtered
 * `svg` to its own box whatever its `overflow` says.
 */
const BLEED = 24;
const BADGE_HEIGHT = 20;

export default function DragGhost({ node, depth, count, position }: Props) {
  const at = useStore(position, (s) => s.at);
  const { width, height, fontSize, iconWidth } = computeNodeDimensions(depth, node.title);
  const { isBlocked, iconColor, iconOpacity, fillColor, fillOpacity, textFill } = computeNodeAppearance(node, depth);
  const isRtl = isRtlText(node.title);
  const iconCx = isRtl ? width - iconWidth / 2 : iconWidth / 2;
  const textX = isRtl ? 4 : iconWidth;
  const textAreaWidth = width - iconWidth - 4;

  if (at === null) return null;
  // On the top corner away from the status glyph, and wider for each further digit.
  const badgeWidth = BADGE_HEIGHT + (String(count).length - 1) * 8;

  return createPortal(
    <svg
      width={width + 2 * BLEED}
      height={height + 2 * BLEED}
      style={{ position: "fixed", left: at.x - width / 2 - BLEED, top: at.y - height / 2 - BLEED, pointerEvents: "none", zIndex: 9999, filter: "drop-shadow(0 4px 8px rgba(0,0,0,0.35))", direction: "ltr" }}
    >
      <g transform={`translate(${BLEED}, ${BLEED})`}>
        <g opacity={0.65}>
          <rect width={width} height={height} rx={6} fill={fillColor} fillOpacity={fillOpacity} stroke="var(--accent)" strokeWidth={2} />
          <NodeIcon kind={node.kind} status={node.status} verdict={node.verdict} expired={node.expired === true} isBlocked={isBlocked} isHabit={isDrawnAsHabit(node)} compound={node.compound === true} cx={iconCx} cy={height / 2} r={(iconWidth - 8) / 2} color={iconColor} opacity={iconOpacity} />
          <foreignObject x={textX} y={4} width={textAreaWidth} height={height - 8} pointerEvents="none">
            <div style={{ width: "100%", height: "100%", display: "flex", alignItems: "center", fontSize, color: textFill, fontFamily: "var(--font-sans)", whiteSpace: "pre-wrap", wordBreak: "break-word", userSelect: "none", WebkitUserSelect: "none", lineHeight: 1.3, direction: isRtl ? "rtl" : "ltr" }}>
              {node.title}
            </div>
          </foreignObject>
        </g>
        {count > 1 && (
          <g data-testid="drag-count" transform={`translate(${isRtl ? 0 : width}, 0)`}>
            <rect x={-badgeWidth / 2} y={-BADGE_HEIGHT / 2} width={badgeWidth} height={BADGE_HEIGHT} rx={BADGE_HEIGHT / 2} fill="var(--text-primary)" stroke="var(--accent)" strokeWidth={2} />
            <text fill="var(--surface)" fontSize={13} fontWeight={700} fontFamily="var(--font-sans)" textAnchor="middle" dominantBaseline="central">{count}</text>
          </g>
        )}
      </g>
    </svg>,
    document.body,
  );
}
