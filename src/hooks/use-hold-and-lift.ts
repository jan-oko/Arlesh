import { useEffect, useRef, type PointerEvent, type TouchEvent } from "react";
import { LONG_PRESS_MS, TAP_SLOP_PX } from "@/utils/touch/gestures";

interface Options {
  onTap: () => void;
  /** A finger held still for the long-press time, and now lifted. */
  onHoldLift: () => void;
}

/**
 * A button with a long-press that acts when the finger **lifts**, inside that gesture (so a field it
 * opens can raise the soft keyboard). The lift of a hold is never also a tap.
 */
export function useHoldAndLift({ onTap, onHoldLift }: Options) {
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const held = useRef(false);
  const from = useRef({ x: 0, y: 0 });

  function clear() {
    if (timer.current !== null) clearTimeout(timer.current);
    timer.current = null;
  }

  useEffect(() => clear, []);

  function cancel() {
    clear();
    held.current = false;
  }

  function lift() {
    held.current = false;
    onHoldLift();
  }

  return {
    onPointerDown: (event: PointerEvent) => {
      cancel();
      from.current = { x: event.clientX, y: event.clientY };
      timer.current = setTimeout(() => {
        timer.current = null;
        held.current = true;
        if (typeof navigator.vibrate === "function") navigator.vibrate(10);
      }, LONG_PRESS_MS);
    },
    onPointerMove: (event: PointerEvent) => {
      if (Math.hypot(event.clientX - from.current.x, event.clientY - from.current.y) > TAP_SLOP_PX) cancel();
    },
    onPointerUp: clear,
    onPointerCancel: cancel,
    onTouchEnd: (event: TouchEvent) => {
      if (!held.current) return;
      // No synthesized click: it would land on whatever the lift just opened.
      event.preventDefault();
      lift();
    },
    // A mouse or a pen has no touch events: its hold lifts as a click.
    onClick: () => {
      if (held.current) lift();
      else onTap();
    },
    onContextMenu: (event: { preventDefault: () => void }) => event.preventDefault(),
  };
}
