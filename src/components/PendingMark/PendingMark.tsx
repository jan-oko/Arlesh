import { useTranslation } from "react-i18next";
import type { RowId } from "@/api/node-id";
import { useBoardStore } from "@/stores/use-board-store";
import styles from "./PendingMark.module.css";

/** The radius of the ring drawn inside an SVG node. */
const SVG_R = 4;

interface Props {
  /** The row the node draws; a node that draws no row has no change to mark. */
  rowId: RowId | undefined;
  /**
   * Where the ring sits, none of which takes any room: `after` a title in a row of a flex layout
   * (in the gap, `--pending-gap`), `end` of a row, in line with what is before it, `inline` at the
   * end of wrapping text, `bullet` over a list item's bullet, or `corner` of a card (every card; `--pending-inset-end` and `--pending-inset-top`
   * move it in on a rounded one). The last two need a positioned parent.
   */
  placement?: "after" | "end" | "inline" | "bullet" | "corner";
  /** Drawn inside an SVG node (the Mindmap), centred here. */
  at?: { x: number; y: number };
}

/**
 * The small turning ring beside a node with a change that is not finished: from the press until the
 * server's answer to it is taken in and shown (ADR 0017, *Three stages*). Which nodes those are is
 * the Replica's to say; this only reads it, so a node that changes nothing else draws nothing.
 */
export default function PendingMark({ rowId, placement = "after", at }: Props) {
  const { t } = useTranslation("statusIcons");
  const pending = useBoardStore((state) => rowId !== undefined && state.unfinished.has(rowId));
  if (!pending) return null;
  const label = t("pendingChange");
  if (at !== undefined) {
    return (
      <g role="img" aria-label={label} pointerEvents="none" data-pending={rowId}>
        <circle className={styles.drawn} cx={at.x} cy={at.y} r={SVG_R} />
      </g>
    );
  }
  return (
    <span className={styles[placement]} role="img" aria-label={label} data-pending={rowId}>
      <span className={styles.ring} />
    </span>
  );
}
