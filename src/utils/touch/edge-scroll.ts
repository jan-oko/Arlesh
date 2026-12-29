/** How near a scroller's top or bottom edge (px) a finger must be for it to scroll that way. */
const EDGE_PX = 48;
/** How far (px) it moves each tick while the finger is there. */
const SCROLL_STEP_PX = 10;
/** The tick (ms) a drag scrolls on. */
export const SCROLL_TICK_MS = 16;

/** What a finger at `y` adds, each tick, to the `scrollTop` of a scroller spanning `box`. */
export function edgeScrollStep(y: number, box: { top: number; bottom: number }): number {
  if (y < box.top + EDGE_PX) return -SCROLL_STEP_PX;
  if (y > box.bottom - EDGE_PX) return SCROLL_STEP_PX;
  return 0;
}
