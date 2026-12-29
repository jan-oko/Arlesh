/**
 * Where a dragged tab row is and where it would drop (`docs/spec/touch.md`), over rows of one height.
 */

/** How far past the first or last place a row may be pulled. */
const OVERSHOOT_PX = 12;

export interface RowDrag {
  /** Where the row stands among the tabs now, and where it stood when the drag began. */
  from: number;
  startedAt: number;
  /** How far the finger has moved over the list since it took the row. */
  moved: number;
  rowHeight: number;
  count: number;
}

/** How far the dragged row is drawn from the place it holds in the list: it stays under the finger. */
export function draggedOffset({ from, startedAt, moved, rowHeight, count }: RowDrag): number {
  // A tab opened or closed above it mid-drag moved its place, not the finger.
  const wanted = moved - (from - startedAt) * rowHeight;
  const lowest = -from * rowHeight - OVERSHOOT_PX;
  const highest = (count - 1 - from) * rowHeight + OVERSHOOT_PX;
  return Math.min(highest, Math.max(lowest, wanted));
}

/** The place the dragged row would drop into. */
export function dropPlace(drag: RowDrag): number {
  if (drag.rowHeight <= 0) return drag.from;
  const place = drag.from + Math.round(draggedOffset(drag) / drag.rowHeight);
  return Math.min(drag.count - 1, Math.max(0, place));
}

/** How far the row at `index` moves to make room for the one dragged from `from` to `to`. */
export function madeRoom(index: number, from: number, to: number, rowHeight: number): number {
  if (index > from && index <= to) return -rowHeight;
  if (index < from && index >= to) return rowHeight;
  return 0;
}
