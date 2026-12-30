/**
 * The touch gestures' geometry (`docs/spec/touch.md`), as pure functions over where and when a
 * finger went down and came up. Nothing here reads an event or a clock: the hook that listens
 * hands the samples in, which is what lets the thresholds be tested as numbers.
 */

/** One touch sample: a screen position and the time it was taken, in milliseconds. */
export interface TouchSample {
  x: number;
  y: number;
  t: number;
}

/** How far a finger may wander and still have tapped, or still be holding still. */
export const TAP_SLOP_PX = 10;
/** How long a finger must hold still for a long-press. */
export const LONG_PRESS_MS = 500;
/** A finger that has held still this long, from going down, gets its quick action menu without lifting. */
export const MENU_HOLD_MS = 1000;
/** The window for the second tap of a double-tap. */
export const DOUBLE_TAP_MS = 300;
/** A flick up, after a hold, is quick: any slower, from the first move, and it is nothing. */
export const FLICK_MAX_MS = 250;
/** A flick up covers at least this much… */
export const FLICK_MIN_PX = 30;
/** …and no more than this: a longer move is not a flick, however fast. */
export const FLICK_MAX_PX = 160;
/** A row swipe covers at least this much sideways. */
export const SWIPE_MIN_PX = 60;
/** And takes no longer than this; a slow sideways drag is not a swipe. */
export const SWIPE_MAX_MS = 800;
/** A move is along an axis when it is at least this many times longer along it than across. */
const AXIS_RATIO = 2;

/** What a single finger's touch, released without a long-press, amounts to. A move up is never one: it is the scroll. */
export type SingleFingerGesture =
  | { kind: "tap" }
  | { kind: "swipe"; direction: "left" | "right" }
  | { kind: "none" };

/** Whether a finger is still within the tap slop of where it went down. */
export function isStill(start: TouchSample, now: TouchSample): boolean {
  return Math.hypot(now.x - start.x, now.y - start.y) <= TAP_SLOP_PX;
}

/**
 * Classifies a released single touch that was not held. A tap stays still; a swipe is long enough
 * sideways. Anything else — any vertical move, at any speed — was a scroll, which the browser has
 * already handled.
 */
export function classifyRelease(start: TouchSample, end: TouchSample): SingleFingerGesture {
  const dx = end.x - start.x;
  const dy = end.y - start.y;
  const duration = end.t - start.t;
  if (isStill(start, end)) return { kind: "tap" };
  const horizontal = Math.abs(dx) >= AXIS_RATIO * Math.abs(dy);
  if (horizontal && Math.abs(dx) >= SWIPE_MIN_PX && duration <= SWIPE_MAX_MS) {
    return { kind: "swipe", direction: dx > 0 ? "right" : "left" };
  }
  return { kind: "none" };
}

/**
 * Whether a finger that held still and then moved was flicked up: quick, short, upward, and not
 * brought back down. `from` is where it went down, timed from when it **started moving** — the hold
 * before that is longer than a flick may take — and `highestY` the highest it reached since.
 */
export function isHeldFlickUp(from: TouchSample, end: TouchSample, highestY: number): boolean {
  const dx = end.x - from.x;
  const rise = from.y - end.y;
  if (end.y - highestY > TAP_SLOP_PX) return false;
  if (end.t - from.t > FLICK_MAX_MS) return false;
  return rise >= AXIS_RATIO * Math.abs(dx) && rise >= FLICK_MIN_PX && rise <= FLICK_MAX_PX;
}

/** Whether a second tap at `now` completes a double-tap begun by a tap at `previous`. */
export function isSecondTap(previous: TouchSample | null, now: TouchSample): boolean {
  if (previous === null) return false;
  return now.t - previous.t <= DOUBLE_TAP_MS && Math.hypot(now.x - previous.x, now.y - previous.y) <= 3 * TAP_SLOP_PX;
}

/** Two fingers' samples, in the order they touched. */
export type TwoFingers = readonly [TouchSample, TouchSample];

/** A two-finger swipe covers at least this much sideways. */
export const TWO_FINGER_SWIPE_MIN_PX = 80;
/** And keeps the fingers this close to their starting spread — more, and it was a pinch. */
const TWO_FINGER_SPREAD_TOLERANCE_PX = 40;

function spread([a, b]: TwoFingers): number {
  return Math.hypot(a.x - b.x, a.y - b.y);
}

function midpoint([a, b]: TwoFingers): { x: number; y: number } {
  return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
}

/**
 * A two-finger swipe left or right — the preset cycle — or `null`. The fingers move together, so
 * their spread barely changes; a pinch changes it, and is not a swipe.
 */
export function classifyTwoFingerSwipe(start: TwoFingers, end: TwoFingers): "left" | "right" | null {
  if (Math.abs(spread(end) - spread(start)) > TWO_FINGER_SPREAD_TOLERANCE_PX) return null;
  const from = midpoint(start);
  const to = midpoint(end);
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  if (Math.abs(dx) < TWO_FINGER_SWIPE_MIN_PX || Math.abs(dx) < AXIS_RATIO * Math.abs(dy)) return null;
  return dx > 0 ? "right" : "left";
}

/**
 * Whether two fingers swiped **up** together — the Up action — judged as the preset swipe is: the
 * fingers keep their spread (a pinch changes it, and is not a swipe), the move covers at least
 * `TWO_FINGER_SWIPE_MIN_PX` and is mostly vertical.
 */
export function isTwoFingerSwipeUp(start: TwoFingers, end: TwoFingers): boolean {
  if (Math.abs(spread(end) - spread(start)) > TWO_FINGER_SPREAD_TOLERANCE_PX) return false;
  const from = midpoint(start);
  const to = midpoint(end);
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  return -dy >= TWO_FINGER_SWIPE_MIN_PX && -dy >= AXIS_RATIO * Math.abs(dx);
}

/** A three-finger tap: from the first finger down to the last up within this long... */
export const THREE_FINGER_TAP_MS = 500;

/** ...with the third finger landing within this long of the first (fingers never land together). */
export const THREE_FINGER_STAGGER_MS = 150;

/**
 * Whether a touch that had `fingers` fingers down at most, none of which moved further than
 * `farthestPx`, which lasted `durationMs` from the first finger down to the last up, and whose
 * third finger landed `staggerMs` after the first, was a three-finger tap.
 */
export function isThreeFingerTap(fingers: number, farthestPx: number, durationMs: number, staggerMs: number): boolean {
  return fingers === 3 && farthestPx <= 2 * TAP_SLOP_PX && durationMs <= THREE_FINGER_TAP_MS
    && staggerMs <= THREE_FINGER_STAGGER_MS;
}

/** The factor two fingers have spread by since they touched: above 1 they moved apart. */
export function pinchScale(start: TwoFingers, now: TwoFingers): number {
  const from = spread(start);
  return from === 0 ? 1 : spread(now) / from;
}

/** One zoom step per this factor of pinch, for the views whose zoom moves in steps. */
export const PINCH_STEP = 1.25;

/** A sideways tab swipe on the bottom bars covers more than this… */
export const TAB_SWIPE_MIN_PX = 40;
/** …and a swipe up, which opens the tab list, more than this. */
export const TAB_SWIPE_UP_MIN_PX = 30;

/** How long the tab canvas takes to settle on a tab, or back. */
export const TAB_SLIDE_MS = 200;
/** The gap between two tabs' panels on the canvas, as `TabCanvas.module.css` draws it. */
export const TAB_PANEL_GAP_PX = 8;
/** How long after a tab changes its new neighbours are prepared: past the settling canvas. */
export const TAB_PREPARE_MS = 300;
/** Where there is no further tab, the canvas moves this fraction of the finger's way… */
const TAB_PULL_RESISTANCE = 0.25;
/** …and never further than this. */
const TAB_PULL_MAX_PX = 48;

/** How far the view follows a finger that moved `dx` sideways on the bars. */
export function tabDragOffset(dx: number, hasNeighbour: boolean): number {
  if (hasNeighbour) return dx;
  return Math.sign(dx) * Math.min(Math.abs(dx) * TAB_PULL_RESISTANCE, TAB_PULL_MAX_PX);
}

/**
 * What a finger that moved from `start` to `end` on the bottom bars did (`docs/spec/touch.md`): a
 * swipe to a side, a swipe up, or neither. The longer axis decides, and speed does not.
 */
export function classifyTabSwipe(start: TouchSample, end: TouchSample): "left" | "right" | "up" | null {
  const dx = end.x - start.x;
  const dy = end.y - start.y;
  if (Math.abs(dx) > TAB_SWIPE_MIN_PX && Math.abs(dx) > Math.abs(dy)) return dx < 0 ? "left" : "right";
  if (-dy > TAB_SWIPE_UP_MIN_PX && Math.abs(dy) >= Math.abs(dx)) return "up";
  return null;
}
