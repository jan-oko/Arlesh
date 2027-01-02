import { useCallback, useEffect, useRef, useState, type CSSProperties, type PointerEvent } from "react";
import { useTabsStore, type Tab } from "@/stores/use-tabs-store";
import { groupOf } from "@/utils/pinned-tabs";
import { SCROLL_TICK_MS, edgeScrollStep } from "@/utils/touch/edge-scroll";
import { draggedOffset, dropPlace, madeRoom, type RowDrag } from "@/utils/touch/tab-drag";

/** What the list draws while a row is carried. */
interface Carried {
  id: string;
  startedAt: number;
  moved: number;
  rowHeight: number;
}

/** How a row is drawn during a drag: lifted under the finger, or making room for the one that is. */
export interface TabRowDrag {
  lifted: boolean;
  style: CSSProperties;
}

export interface TabDrag {
  dragging: boolean;
  /** A finger (or the mouse) went down on the grip of tab `id`: the row lifts at once. */
  start: (id: string, event: PointerEvent<HTMLElement>) => void;
  /** Puts the row back and writes nothing. */
  cancel: () => void;
  /** Absent when nothing is being dragged. */
  row: (index: number) => TabRowDrag | undefined;
}

function placeOf(id: string): number {
  return useTabsStore.getState().tabs.findIndex((tab) => tab.id === id);
}

function asRowDrag(carried: Carried, tabs: readonly Tab[], from: number): RowDrag {
  return { from, ...groupOf(tabs, from), startedAt: carried.startedAt, moved: carried.moved, rowHeight: carried.rowHeight };
}

/**
 * Reordering the phone's tab list by its grips (`docs/spec/touch.md`). The order is written once,
 * on the drop, through the store's `moveTab`; the row is followed by its tab's id, so a tab opened
 * or closed mid-drag cannot make another one move.
 */
export function useTabDrag(): TabDrag {
  const tabs = useTabsStore((s) => s.tabs);
  const [carried, setCarried] = useState<Carried | null>(null);
  // Takes down the listeners and the scrolling of the drag under way.
  const release = useRef<(() => void) | null>(null);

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
    // Measured against the list, so scrolling it (or the keyboard closing) counts as movement too.
    const grabbedAt = event.clientY - list.getBoundingClientRect().top;
    let y = event.clientY;
    let held: Carried = { id, startedAt: placeOf(id), moved: 0, rowHeight: row.offsetHeight };
    setCarried(held);
    if (typeof navigator.vibrate === "function") navigator.vibrate(10);

    function follow() {
      if (!list) return;
      held = { ...held, moved: y - list.getBoundingClientRect().top - grabbedAt };
      setCarried(held);
    }

    function onMove(moved: globalThis.PointerEvent) {
      if (moved.pointerId !== pointerId) return;
      y = moved.clientY;
      follow();
    }

    function onUp(lifted: globalThis.PointerEvent) {
      if (lifted.pointerId !== pointerId) return;
      const from = placeOf(held.id);
      const { tabs: now, moveTab } = useTabsStore.getState();
      cancel();
      if (from !== -1) moveTab(from, dropPlace(asRowDrag(held, now, from)));
    }

    function onCancel(cancelled: globalThis.PointerEvent) {
      if (cancelled.pointerId === pointerId) cancel();
    }

    const scrolling = setInterval(() => {
      const scroller = list.closest("[data-sheet-body]");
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

  const from = carried === null ? -1 : tabs.findIndex((tab) => tab.id === carried.id);
  const row = useCallback((index: number): TabRowDrag | undefined => {
    if (carried === null || from === -1) return undefined;
    const drag = asRowDrag(carried, tabs, from);
    const lifted = index === from;
    const offset = lifted ? draggedOffset(drag) : madeRoom(index, from, dropPlace(drag), drag.rowHeight);
    return { lifted, style: { transform: `translateY(${offset}px)` } };
  }, [carried, from, tabs]);

  return { dragging: carried !== null, start, cancel, row };
}
