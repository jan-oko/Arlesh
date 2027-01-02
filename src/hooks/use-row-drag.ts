import { useCallback, useEffect, useRef, useState, type CSSProperties, type PointerEvent } from "react";
import { SCROLL_TICK_MS, edgeScrollStep } from "@/utils/touch/edge-scroll";
import { draggedOffset, dropPlace, madeRoom, type RowDrag } from "@/utils/touch/tab-drag";

/** What scrolls while a row is carried to its edge: a bottom sheet's body, or the list itself. */
const SCROLLERS = "[data-sheet-body], [data-drag-scroller]";

/** What the list draws while a row is carried. */
interface Carried {
  id: string;
  startedAt: number;
  moved: number;
  rowHeight: number;
}

/** The list a drag reorders. */
export interface RowSource {
  /** The rows' ids in order, as they are at the moment of asking. */
  ids: () => readonly string[];
  /** The places the row at `from` may drop into. */
  boundsOf: (from: number) => { first: number; last: number };
  /** Row `id` was let go at `to`. */
  drop: (id: string, from: number, to: number) => void;
}

/** How a row is drawn during a drag: lifted under the finger, or making room for the one that is. */
export interface DraggedRow {
  lifted: boolean;
  style: CSSProperties;
}

export interface RowDragging {
  dragging: boolean;
  /** A finger (or the mouse) went down on the grip of row `id`: the row lifts at once. */
  start: (id: string, event: PointerEvent<HTMLElement>) => void;
  /** Puts the row back and writes nothing. */
  cancel: () => void;
  /** Absent when nothing is being dragged. */
  row: (index: number) => DraggedRow | undefined;
}

/**
 * Reordering a list of `li` rows of one height by their grips. Nothing is written until the drop,
 * and the row is followed by its id, so a row added or removed mid-drag cannot make another move.
 * The caller re-renders when its list changes.
 */
export function useRowDrag(source: RowSource): RowDragging {
  const [carried, setCarried] = useState<Carried | null>(null);
  const latest = useRef(source);
  // Takes down the listeners and the scrolling of the drag under way.
  const release = useRef<(() => void) | null>(null);

  useEffect(() => { latest.current = source; });

  const cancel = useCallback(() => {
    release.current?.();
    release.current = null;
    setCarried(null);
  }, []);

  useEffect(() => () => release.current?.(), []);

  const start = useCallback((id: string, event: PointerEvent<HTMLElement>) => {
    const row = event.currentTarget.closest("li");
    const list = row?.parentElement;
    if (release.current !== null || event.button > 0 || !row || !list) return;
    // A rename under way is saved, as a tap elsewhere saves it.
    if (document.activeElement instanceof HTMLInputElement) document.activeElement.blur();

    const pointerId = event.pointerId;
    // Measured against the list's rows, so scrolling (or the keyboard closing) counts as movement.
    const alongList = (clientY: number) => clientY - (list?.getBoundingClientRect().top ?? 0) + (list?.scrollTop ?? 0);
    const grabbedAt = alongList(event.clientY);
    let y = event.clientY;
    let held: Carried = { id, startedAt: latest.current.ids().indexOf(id), moved: 0, rowHeight: row.offsetHeight };
    setCarried(held);
    if (typeof navigator.vibrate === "function") navigator.vibrate(10);

    function follow() {
      held = { ...held, moved: alongList(y) - grabbedAt };
      setCarried(held);
    }

    function onMove(moved: globalThis.PointerEvent) {
      if (moved.pointerId !== pointerId) return;
      y = moved.clientY;
      follow();
    }

    function onUp(lifted: globalThis.PointerEvent) {
      if (lifted.pointerId !== pointerId) return;
      const { ids, boundsOf, drop } = latest.current;
      const from = ids().indexOf(held.id);
      cancel();
      if (from !== -1) drop(held.id, from, dropPlace(asRowDrag(held, from, boundsOf(from))));
    }

    function onCancel(cancelled: globalThis.PointerEvent) {
      if (cancelled.pointerId === pointerId) cancel();
    }

    const scrolling = setInterval(() => {
      const scroller = list.closest(SCROLLERS);
      if (scroller === null) return;
      const before = scroller.scrollTop;
      // Only once the finger has moved: a grip near an edge must not scroll by being touched.
      if (held.moved !== 0) scroller.scrollTop += edgeScrollStep(y, scroller.getBoundingClientRect());
      if (scroller.scrollTop !== before) follow();
    }, SCROLL_TICK_MS);

    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onCancel);
    release.current = () => {
      clearInterval(scrolling);
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onCancel);
    };
  }, [cancel]);

  const from = carried === null ? -1 : source.ids().indexOf(carried.id);
  const row = useCallback((index: number): DraggedRow | undefined => {
    if (carried === null || from === -1) return undefined;
    const drag = asRowDrag(carried, from, latest.current.boundsOf(from));
    const lifted = index === from;
    const offset = lifted ? draggedOffset(drag) : madeRoom(index, from, dropPlace(drag), drag.rowHeight);
    return { lifted, style: { transform: `translateY(${offset}px)` } };
  }, [carried, from]);

  return { dragging: carried !== null, start, cancel, row };
}

function asRowDrag(carried: Carried, from: number, bounds: { first: number; last: number }): RowDrag {
  return { from, ...bounds, startedAt: carried.startedAt, moved: carried.moved, rowHeight: carried.rowHeight };
}
