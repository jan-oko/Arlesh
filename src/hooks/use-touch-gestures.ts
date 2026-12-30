import { useEffect, useRef, type RefObject } from "react";
import {
  DOUBLE_TAP_MS, LONG_PRESS_MS, MENU_HOLD_MS, SWIPE_MIN_PX, classifyRelease, isHeldFlickUp, isSecondTap, isStill, isTwoFingerSwipeUp,
  type TouchSample, type TwoFingers,
} from "@/utils/touch/gestures";
import { prefersReducedMotion } from "@/utils/prefers-reduced-motion";
import { FLY_OUT_MS, RETURN_AFTER_MS, slideOffset, slideOutcome } from "@/utils/touch/swipe-slide";

/** What a view does with each gesture on one of its nodes (`id`), or on empty space (`null`). */
export interface TouchGestureHandlers {
  onTap: (id: string | null) => void;
  onDoubleTap: (id: string | null) => void;
  /**
   * A finger held still on a node: the node is selected and its quick action menu opens, at the
   * lift or, still down, `MENU_HOLD_MS` after it landed. The menu is the node's own `contextmenu`:
   * the webview's, raised while the finger is down, is kept from the node until then, since the
   * hold may yet become a flick. A node that takes none is only selected, at the lift.
   */
  onLongPress: (id: string) => void;
  /**
   * A finger held on a node and then flicked up, without lifting. Never where `holdDrag` takes the
   * move, and a move up with no hold is the browser's scroll. `target` is the element the finger
   * went down on, for a view that asks where it was.
   */
  onFlickUp: (id: string, target: Element) => void;
  onSwipe: (id: string | null, direction: "left" | "right", target: Element) => void;
  /**
   * Whether a tap on `id` waits out the double-tap window before it counts: the tap that deselects
   * the selected node must not fire when it turns out to be the first half of "go into".
   */
  defersTap: (id: string) => boolean;
  /**
   * Whether swiping `id` in `direction` moves its element out of its place (a Plan card crossing
   * to the other pane). Such an element follows the finger all the way and, past the threshold,
   * flies out in the swipe's direction before `onSwipe` fires; any other only nudges. Absent, none do.
   */
  flysOut?: (id: string, direction: "left" | "right") => boolean;
  /**
   * A finger held on a node and then moved: the Mindmap's drag. Absent, holding and moving is
   * the flick up or nothing. `start` is told where the finger went down; `move` and `end` where it is.
   */
  holdDrag?: {
    start: (id: string, x: number, y: number) => void;
    move: (x: number, y: number) => void;
    end: (x: number, y: number) => void;
  };
  /**
   * Rows that follow the finger and show what letting go would do (the phone's node search). Given
   * this, the first move past the tap slop picks the axis for the whole touch: a sideways one is a
   * swipe, at any speed, that acts past `SWIPE_MIN_PX`; a vertical one is the browser's scroll.
   * Neither is ever also a tap. A held row does not move, and scrolling lets the hold go.
   */
  follow?: {
    /** Where the finger on `id` is, sideways from where it went down; `null` once it lets go. */
    slide: (id: string, dx: number | null) => void;
    /** The row a hold has registered on, while the finger is still down; `null` once it is not. */
    hold: (id: string | null) => void;
  };
  /** Two fingers swiped up together, anywhere in the container. Never also a one-finger gesture. */
  onTwoFingerUp?: () => void;
}

interface Options {
  /** The attribute a node's element carries its id in — `data-row-id`, `data-node-id`. */
  idAttribute: string;
  /** Off where there is no touchscreen: the listeners are not attached at all. */
  enabled: boolean;
  /** Whether a sideways move slides the row under the finger as feedback. */
  slidesRows?: boolean;
}

/** A touch on one of these is the control's own, and never a gesture of the surface around it. */
const OWN_TOUCH = "input, textarea, select, [contenteditable], [data-gesture-skip]";

interface Press {
  start: TouchSample;
  last: TouchSample;
  id: string | null;
  element: HTMLElement | null;
  target: Element;
  held: boolean;
  dragging: boolean;
  /** Whether the swipe in the direction the finger is going would fly this element out. */
  leaves: boolean;
  /** The axis a followed row's finger has taken, once it has moved. */
  axis: "x" | "y" | null;
  /** When the finger first left the tap slop: a held flick is timed from here. */
  movedAt: number | null;
  /** The highest the finger has been since. */
  highestY: number;
  /** The quick action menu the webview asked for during this touch, held back for now. */
  menu: AskedMenu | null;
  /** Whether the menu has opened with the finger still down: the rest of the touch does nothing. */
  menuShown: boolean;
}

/** Where a `contextmenu` is wanted, and on what. */
interface AskedMenu {
  target: EventTarget;
  x: number;
  y: number;
}

/** Raises a `contextmenu` for the node's own handler to answer; returns whether one took it. */
function raiseContextMenu({ target, x, y }: AskedMenu): boolean {
  const event = new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: x, clientY: y, button: 2 });
  return !target.dispatchEvent(event);
}

/** A touch with two or more fingers in progress: a pinch, a two-finger swipe or a multi-finger tap. */
interface MultiTouch {
  startedAt: number;
  /** The most fingers that were down together. */
  fingers: number;
  /** Where each finger (by position in `touches`) first went down. */
  origins: TouchSample[];
  /** The first two fingers' latest positions, for the two-finger swipe. */
  firstTwoStart: TwoFingers | null;
  firstTwoLast: TwoFingers | null;
  /** The farthest any finger has strayed from where it went down. */
  farthest: number;
}

/** Narrows a listener's event without a cast — an SVG and an HTML container share one listener. */
function isTouchEvent(event: Event): event is TouchEvent {
  return "touches" in event && "changedTouches" in event;
}

/** A touch listener as `addEventListener` takes it on either kind of element. */
function forTouch(listener: (event: TouchEvent) => void): (event: Event) => void {
  return (event) => { if (isTouchEvent(event)) listener(event); };
}

function sample(touch: Touch, time: number): TouchSample {
  return { x: touch.clientX, y: touch.clientY, t: time };
}

/**
 * Recognises the single-finger gestures of `docs/spec/touch.md` on a view's container and hands
 * each to the view with the id of the node it landed on. Delegated: one set of listeners on the
 * container, the node found by `idAttribute`, so a row needs no wiring of its own.
 *
 * A recognised tap or swipe takes the touch's synthetic mouse events and click with it
 * (`preventDefault` on `touchend`), so a row's own click handler does not select it a second time.
 * A touch that starts on a field, or on a control marked `data-gesture-skip` (a status button), is
 * left entirely to that control.
 */
export function useTouchGestures(
  containerRef: RefObject<HTMLElement | SVGElement | null>,
  handlers: TouchGestureHandlers,
  { idAttribute, enabled, slidesRows = false }: Options,
): void {
  const latest = useRef(handlers);
  useEffect(() => {
    latest.current = handlers;
  });

  useEffect(() => {
    const container = containerRef.current;
    if (!enabled || container === null) return;

    let press: Press | null = null;
    let holdTimer: ReturnType<typeof setTimeout> | null = null;
    let tapTimer: ReturnType<typeof setTimeout> | null = null;
    let lastTap: (TouchSample & { id: string | null }) | null = null;
    let lastTouchAt = -Infinity;
    /** Set while our own `contextmenu` is on its way to the node, so it is not held back again. */
    let raising = false;
    let flyTimer: ReturnType<typeof setTimeout> | null = null;
    let returnTimer: ReturnType<typeof setTimeout> | null = null;

    function clearHold() {
      if (holdTimer !== null) clearTimeout(holdTimer);
      holdTimer = null;
    }

    /** Opens the node's menu where the webview asked for it, or else under the finger. */
    function openMenu(current: Press): boolean {
      raising = true;
      const taken = raiseContextMenu(current.menu ?? { target: current.target, x: current.last.x, y: current.last.y });
      raising = false;
      return taken;
    }

    /** The finger has held still long enough for the menu, without waiting for the lift. */
    function onMenuDue() {
      if (press === null || press.id === null || !openMenu(press)) return;
      press.menuShown = true;
      latest.current.onLongPress(press.id);
    }

    function slide(element: HTMLElement | null, dx: number, leaves: boolean) {
      if ((!slidesRows && !leaves) || element === null || prefersReducedMotion()) return;
      element.style.transform = dx === 0 ? "" : `translateX(${slideOffset(dx, leaves)}px)`;
      element.style.transition = dx === 0 ? "transform 0.15s ease" : "none";
    }

    /** Lets a followed row go: it is back in its place, and no longer held. */
    function letGo(current: Press | null) {
      const follow = latest.current.follow;
      if (follow === undefined || current === null || current.id === null) return;
      follow.hold(null);
      follow.slide(current.id, null);
    }

    function trackFollowed(current: Press, follow: NonNullable<TouchGestureHandlers["follow"]>) {
      if (current.id === null) return;
      const dx = current.last.x - current.start.x;
      const axis = Math.abs(dx) > Math.abs(current.last.y - current.start.y) ? "x" : "y";
      // A held row stays put and still opens on the lift; only a scroll takes the hold away.
      if (current.held && axis === "x") return;
      if (current.held) follow.hold(null);
      current.held = false;
      current.axis ??= axis;
      if (current.axis === "x") follow.slide(current.id, dx);
    }

    /** The lift of a followed row that moved: a swipe past the threshold, or nothing. Never a tap. */
    function releaseFollowed(current: Press, end: TouchSample) {
      const dx = end.x - current.start.x;
      if (current.axis !== "x" || Math.abs(dx) < SWIPE_MIN_PX) return;
      latest.current.onSwipe(current.id, dx > 0 ? "right" : "left", current.target);
    }

    /** Springs an element back to its place, whether it was dragged or flown out. */
    function settle(element: HTMLElement) {
      element.style.transition = "transform 0.15s ease, opacity 0.15s ease";
      element.style.transform = "";
      element.style.opacity = "";
    }

    /**
     * Slides a committed element out the way it was swiped, then runs `done`. If the action leaves
     * the element in place (a refused move), it springs back a moment later. With reduced motion
     * there is no slide at all: `done` runs at once.
     */
    function flyOut(element: HTMLElement | null, direction: "left" | "right", done: () => void) {
      if (element === null || prefersReducedMotion()) { done(); return; }
      const distance = (element.offsetWidth || window.innerWidth) * (direction === "right" ? 1 : -1);
      element.style.transition = `transform ${FLY_OUT_MS}ms ease-in, opacity ${FLY_OUT_MS}ms ease-in`;
      element.style.transform = `translateX(${distance}px)`;
      element.style.opacity = "0";
      flyTimer = setTimeout(() => {
        flyTimer = null;
        done();
        returnTimer = setTimeout(() => { returnTimer = null; settle(element); }, RETURN_AFTER_MS);
      }, FLY_OUT_MS);
    }

    let multi: MultiTouch | null = null;

    function firstTwo(touches: TouchList, time: number): TwoFingers | null {
      const [a, b] = [touches[0], touches[1]];
      return a === undefined || b === undefined ? null : [sample(a, time), sample(b, time)];
    }

    function trackMulti(event: TouchEvent) {
      const count = event.touches.length;
      if (multi === null) {
        multi = { startedAt: event.timeStamp, fingers: count, origins: [], firstTwoStart: null, firstTwoLast: null, farthest: 0 };
      }
      multi.fingers = Math.max(multi.fingers, count);
      for (let index = 0; index < count; index += 1) {
        const touch = event.touches[index];
        if (touch !== undefined && multi.origins[index] === undefined) multi.origins[index] = sample(touch, event.timeStamp);
      }
      // The swipe is judged from the moment the second finger landed (a third finger voids it).
      if (count === 2 && multi.firstTwoStart === null) multi.firstTwoStart = firstTwo(event.touches, event.timeStamp);
      multi.firstTwoLast = firstTwo(event.touches, event.timeStamp);
    }

    function trackMultiMove(event: TouchEvent) {
      if (multi === null) return;
      for (let index = 0; index < event.touches.length; index += 1) {
        const touch = event.touches[index];
        const origin = multi.origins[index];
        if (touch !== undefined && origin !== undefined) {
          multi.farthest = Math.max(multi.farthest, Math.hypot(touch.clientX - origin.x, touch.clientY - origin.y));
        }
      }
      if (event.touches.length === 2) multi.firstTwoLast = firstTwo(event.touches, event.timeStamp);
    }

    /** Ends a multi-finger touch once the last finger is up: a swipe of two (the tap of three is `useThreeFingerTap`'s). */
    function finishMulti() {
      const finished = multi;
      multi = null;
      if (finished === null) return;
      const on = latest.current;
      const { firstTwoStart: from, firstTwoLast: to } = finished;
      if (finished.fingers === 2 && from !== null && to !== null && isTwoFingerSwipeUp(from, to)) on.onTwoFingerUp?.();
    }

    function onTouchStart(event: TouchEvent) {
      lastTouchAt = event.timeStamp;
      if (event.touches.length !== 1) {
        // A second finger: this is a pinch or a two-finger swipe, never a node
        // gesture: whatever the first finger had begun is cancelled, and the rest of this touch is
        // read only by `finishMulti`.
        clearHold();
        if (press !== null) slide(press.element, 0, press.leaves);
        letGo(press);
        press = null;
        trackMulti(event);
        return;
      }
      multi = null;
      const touch = event.touches[0];
      const target = event.target;
      // A control's mark counts from inside this surface only: a panel marked so that the view it
      // is drawn in leaves it alone still takes its own gestures.
      const own = target instanceof Element ? target.closest(OWN_TOUCH) : null;
      if (touch === undefined || !(target instanceof Element) || (own !== null && container?.contains(own) === true)) {
        press = null;
        return;
      }
      const nodeElement = target.closest(`[${idAttribute}]`);
      const id = nodeElement !== null && container?.contains(nodeElement) === true
        ? nodeElement.getAttribute(idAttribute)
        : null;
      const start = sample(touch, event.timeStamp);
      press = {
        start, last: start, id,
        element: nodeElement instanceof HTMLElement ? nodeElement : null,
        target,
        held: false, dragging: false, leaves: false, axis: null,
        movedAt: null, highestY: start.y, menu: null, menuShown: false,
      };
      clearHold();
      if (id === null) return;
      holdTimer = setTimeout(() => {
        if (press === null) return;
        press.held = true;
        latest.current.follow?.hold(id);
        // The hold's only feedback for now: the finger may yet flick.
        if (typeof navigator.vibrate === "function") navigator.vibrate(10);
        // The same handle, so whatever ends the hold ends the wait for the menu too.
        if (latest.current.follow === undefined) holdTimer = setTimeout(onMenuDue, MENU_HOLD_MS - LONG_PRESS_MS);
      }, LONG_PRESS_MS);
    }

    function onTouchMove(event: TouchEvent) {
      trackMultiMove(event);
      const touch = event.touches[0];
      if (press === null || touch === undefined || event.touches.length !== 1) return;
      press.last = sample(touch, event.timeStamp);
      const follow = latest.current.follow;
      // A held node's move is never the browser's scroll. The hold has not moved until now, so the
      // browser has not begun to scroll and the move can still be cancelled — from the very first
      // one, inside the slop too. A move that began without a hold is never cancelled.
      if (press.held && follow === undefined && event.cancelable) event.preventDefault();
      if (isStill(press.start, press.last)) return;
      clearHold();
      if (follow !== undefined) {
        trackFollowed(press, follow);
        return;
      }
      press.movedAt ??= event.timeStamp;
      press.highestY = Math.min(press.highestY, press.last.y);
      const drag = latest.current.holdDrag;
      if (press.held && drag !== undefined && press.id !== null) {
        if (!press.dragging) drag.start(press.id, press.start.x, press.start.y);
        press.dragging = true;
        drag.move(press.last.x, press.last.y);
        return;
      }
      // A held node that moves is a flick up or nothing: it does not slide as a swipe would.
      if (press.held) return;
      const dx = press.last.x - press.start.x;
      if (Math.abs(dx) > 2 * Math.abs(press.last.y - press.start.y)) {
        const direction = dx > 0 ? "right" : "left";
        press.leaves = press.id !== null && latest.current.flysOut?.(press.id, direction) === true;
        slide(press.element, dx, press.leaves);
      }
    }

    /** The lift of a held node that was not dragged: the hold itself, a flick up, or nothing. */
    function releaseHeld(current: Press, id: string, end: TouchSample) {
      // The menu is open: the lift, wherever it is, asks for nothing more.
      if (current.menuShown) return;
      const on = latest.current;
      const stayed = current.movedAt === null && isStill(current.start, end);
      // A followed row does not move under a hold: however it is lifted, it was held.
      if (on.follow !== undefined || stayed) {
        // A followed row's `contextmenu` was never held back: it has had the webview's already.
        if (on.follow === undefined) openMenu(current);
        on.onLongPress(id);
        return;
      }
      const from = { ...current.start, t: current.movedAt ?? end.t };
      if (isHeldFlickUp(from, end, current.highestY)) on.onFlickUp(id, current.target);
    }

    function onTouchEnd(event: TouchEvent) {
      clearHold();
      if (multi !== null && event.touches.length === 0) finishMulti();
      const current = press;
      press = null;
      if (current === null || event.touches.length > 0) return;
      const touch = event.changedTouches[0];
      const end = touch === undefined ? current.last : sample(touch, event.timeStamp);
      const on = latest.current;
      letGo(current);
      if (current.axis !== null) {
        event.preventDefault();
        releaseFollowed(current, end);
        return;
      }
      const gesture = classifyRelease(current.start, end);
      const commits = gesture.kind === "swipe" && current.leaves && slideOutcome(end.x - current.start.x) === "commit";
      // A committed swipe keeps the element where the finger left it until it has flown out.
      if (!commits) slide(current.element, 0, current.leaves);

      if (current.dragging) {
        event.preventDefault();
        on.holdDrag?.end(end.x, end.y);
        return;
      }
      // The webview's own long-press may be shorter than ours: its asking is a hold too, if the
      // finger has stayed where it was.
      const askedInPlace = current.menu !== null && current.movedAt === null && isStill(current.start, end);
      if (current.id !== null && (current.held || askedInPlace)) {
        event.preventDefault();
        releaseHeld(current, current.id, end);
        return;
      }

      if (gesture.kind === "none") return;
      // A tap on no node is the control's under it — a path header's segment, a pane's button.
      if (gesture.kind === "tap" && current.id === null) return;
      event.preventDefault();
      if (gesture.kind === "swipe") {
        const { id, target } = current;
        const direction = gesture.direction;
        if (commits) flyOut(current.element, direction, () => latest.current.onSwipe(id, direction, target));
        else on.onSwipe(id, direction, target);
        return;
      }

      if (lastTap !== null && lastTap.id === current.id && isSecondTap(lastTap, end)) {
        if (tapTimer !== null) clearTimeout(tapTimer);
        tapTimer = null;
        lastTap = null;
        on.onDoubleTap(current.id);
        return;
      }
      lastTap = { ...end, id: current.id };
      if (current.id !== null && on.defersTap(current.id)) {
        const id = current.id;
        tapTimer = setTimeout(() => { tapTimer = null; latest.current.onTap(id); }, DOUBLE_TAP_MS);
        return;
      }
      on.onTap(current.id);
    }

    function onTouchCancel() {
      clearHold();
      multi = null;
      if (press !== null) slide(press.element, 0, press.leaves);
      if (press?.dragging === true) latest.current.holdDrag?.end(press.last.x, press.last.y);
      letGo(press);
      press = null;
    }

    // A long-press makes the webview raise its own context menu; a touch's gestures are ours. On a
    // node it is held back from the node until the lift or `onMenuDue`, so a hold that becomes a
    // flick or a drag in time opens no menu; once the menu is open it is swallowed. A followed row
    // has none to hold back.
    function onContextMenu(event: Event) {
      if (raising) return;
      if (press?.menuShown !== true && event.timeStamp - lastTouchAt >= 2000) return;
      event.preventDefault();
      if (press === null || press.id === null || latest.current.follow !== undefined) return;
      if (!(event instanceof MouseEvent) || event.target === null) return;
      event.stopPropagation();
      press.menu = { target: event.target, x: event.clientX, y: event.clientY };
    }

    const listeners: ReadonlyArray<[string, (event: Event) => void, AddEventListenerOptions]> = [
      ["touchstart", forTouch(onTouchStart), { passive: true }],
      // Not passive: a hold-and-drag cancels the scroll its first move would start.
      ["touchmove", forTouch(onTouchMove), { passive: false }],
      // Not passive: a recognised gesture cancels the touch's synthetic mouse events and click.
      ["touchend", forTouch(onTouchEnd), { passive: false }],
      ["touchcancel", onTouchCancel, {}],
      ["contextmenu", onContextMenu, { capture: true }],
    ];
    for (const [type, listener, options] of listeners) container.addEventListener(type, listener, options);
    return () => {
      clearHold();
      if (tapTimer !== null) clearTimeout(tapTimer);
      if (flyTimer !== null) clearTimeout(flyTimer);
      if (returnTimer !== null) clearTimeout(returnTimer);
      for (const [type, listener, options] of listeners) container.removeEventListener(type, listener, options);
    };
  }, [containerRef, enabled, idAttribute, slidesRows]);
}
