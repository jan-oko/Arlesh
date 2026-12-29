import { useEffect, useRef, type RefObject } from "react";
import { LONG_PRESS_MS, classifyTabSwipe, isStill, type TouchSample } from "@/utils/touch/gestures";

/** What a swipe on the bottom bars does. */
export interface TabSwipeHandlers {
  /** A sideways swipe: `1` for the next tab (leftwards), `-1` for the previous. */
  onStep: (delta: 1 | -1) => void;
  onSwipeUp: () => void;
  /** The finger is moving sideways, `dx` from where it went down (`0` once it turns upwards). */
  onDrag: (dx: number) => void;
  /** A touch that was dragging ended without a sideways swipe: a short one, a cancel, a second finger. */
  onDragCancel: () => void;
}

/** A swipe begins on a bar that says so, never on a sheet one of them opened. */
const SWIPE_SURFACE = "[data-tab-swipe]";

/**
 * The one-finger swipes of the action bar and the bottom navigation, read on the container that
 * holds them. A recognised swipe cancels the touch's click, so it never also presses the button it
 * began on. A finger held still for the long-press time, or joined by a second, is no swipe.
 * While the finger moves sideways it is reported, so the view can follow it.
 */
export function useTabSwipe(containerRef: RefObject<HTMLElement | null>, handlers: TabSwipeHandlers): void {
  const latest = useRef(handlers);
  useEffect(() => {
    latest.current = handlers;
  });

  useEffect(() => {
    const container = containerRef.current;
    if (container === null) return;
    let start: TouchSample | null = null;
    let holdTimer: ReturnType<typeof setTimeout> | null = null;
    let moved = false;
    let dragging = false;

    function cancelDrag() {
      if (dragging) latest.current.onDragCancel();
      dragging = false;
    }

    function clearHold() {
      if (holdTimer !== null) clearTimeout(holdTimer);
      holdTimer = null;
    }

    function forget() {
      clearHold();
      start = null;
    }

    function abandon() {
      forget();
      cancelDrag();
    }

    function onTouchStart(event: TouchEvent) {
      abandon();
      const touch = event.touches[0];
      const target = event.target;
      if (event.touches.length !== 1 || touch === undefined) return;
      if (!(target instanceof Element) || target.closest(SWIPE_SURFACE) === null) return;
      start = { x: touch.clientX, y: touch.clientY, t: event.timeStamp };
      moved = false;
      holdTimer = setTimeout(() => { if (!moved) start = null; }, LONG_PRESS_MS);
    }

    function onTouchMove(event: TouchEvent) {
      const touch = event.touches[0];
      if (start === null || touch === undefined) return;
      if (isStill(start, { x: touch.clientX, y: touch.clientY, t: event.timeStamp })) return;
      moved = true;
      const dx = touch.clientX - start.x;
      const sideways = Math.abs(dx) > Math.abs(touch.clientY - start.y);
      if (!sideways && !dragging) return;
      dragging = true;
      latest.current.onDrag(sideways ? dx : 0);
    }

    function onTouchEnd(event: TouchEvent) {
      const from = start;
      forget();
      const touch = event.changedTouches[0];
      const swipe = from === null || touch === undefined || event.touches.length > 0
        ? null
        : classifyTabSwipe(from, { x: touch.clientX, y: touch.clientY, t: event.timeStamp });
      if (swipe === "left" || swipe === "right") {
        // The step takes the view over from where the finger left it.
        dragging = false;
        event.preventDefault();
        latest.current.onStep(swipe === "left" ? 1 : -1);
        return;
      }
      cancelDrag();
      if (swipe === null) return;
      event.preventDefault();
      latest.current.onSwipeUp();
    }

    container.addEventListener("touchstart", onTouchStart, { passive: true });
    container.addEventListener("touchmove", onTouchMove, { passive: true });
    // Not passive: a swipe cancels the touch's synthetic click.
    container.addEventListener("touchend", onTouchEnd, { passive: false });
    container.addEventListener("touchcancel", abandon);
    return () => {
      abandon();
      container.removeEventListener("touchstart", onTouchStart);
      container.removeEventListener("touchmove", onTouchMove);
      container.removeEventListener("touchend", onTouchEnd);
      container.removeEventListener("touchcancel", abandon);
    };
  }, [containerRef]);
}
