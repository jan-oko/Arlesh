import { isFlowItemType } from "@/api/flows";
import type { NodeKind } from "@/utils/tree-layout";

/** Where a Flow item's two icons go, both in units of the node's own icon radius. */
export interface FlowMarkLayout {
  /** The little Flow or Habit icon's radius. */
  markRadius: number;
  /** Its centre, from the centre of the pair. */
  markOffset: number;
  /** The node's own icon's centre, from the centre of the pair. */
  ownOffset: number;
  /** From the little icon's top to the own icon's bottom. */
  height: number;
  /** How much heavier than usual the little icon is stroked. */
  markWeight: number;
}

/** How much of a row glyph's square the icon's radius fills. */
export const GLYPH_FILL = 0.9;

const MARK_SCALE = 0.8;
const GAP = 2;
/** The icon radius at depth 4 and deeper, where the little icon's waves need the extra weight. */
const SMALL_RADIUS = 5;
const SMALL_WEIGHT = 1.4;

/** How tall a row's glyph is: its square, or for a Flow item's pair what the two icons need. */
export function glyphHeight(kind: NodeKind, halfSize: number): number {
  const side = 2 * halfSize;
  if (!isFlowItemType(kind)) return side;
  return Math.max(side, Math.ceil(flowMarkLayout(halfSize * GLYPH_FILL).height));
}

/**
 * A Flow item's little icon stacked above its own, the pair centred on one point. The own icon keeps
 * its radius; the pair fits the node at every depth, so no node grows for it.
 */
export function flowMarkLayout(r: number): FlowMarkLayout {
  const markRadius = r * MARK_SCALE;
  return {
    markRadius,
    markOffset: -(r + GAP / 2),
    ownOffset: markRadius + GAP / 2,
    height: 2 * markRadius + GAP + 2 * r,
    markWeight: r <= SMALL_RADIUS ? SMALL_WEIGHT : 1,
  };
}
