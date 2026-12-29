import { useEffect, useState } from "react";
import { flushSync } from "react-dom";
import { useTabCanvasStore } from "@/stores/use-tab-canvas-store";
import { prefersReducedMotion } from "@/utils/prefers-reduced-motion";
import { TAB_PANEL_GAP_PX, TAB_SLIDE_MS } from "@/utils/touch/gestures";

/** The strip of tab panels (`TabCanvas`): what moves with a tab swipe. */
const STRIP = "[data-tab-strip]";
/** Set on the strip while it is off its resting place. */
const MOVING_ATTRIBUTE = "data-moving";

/** Moves the tab canvas as the bars are swiped (`docs/spec/touch.md`). */
export interface TabSlide {
  /** Puts the canvas `offset` pixels from where the drag found it, under the finger. */
  follow: (offset: number) => void;
  /** Takes it back to the open tab. */
  springBack: () => void;
  /**
   * Changes the tab by running `change` and settles the canvas on it, from where the finger left
   * off. `delta` is `1` for the next tab. The change never waits for the movement.
   */
  slide: (delta: 1 | -1, change: () => void) => void;
  /** Leaves the canvas at rest. */
  rest: () => void;
}

/** The horizontal translation an element is drawn at, part way through a transition included. */
export function translationOf(element: Element): number {
  const transform = window.getComputedStyle(element).transform;
  const matrix = /^matrix\(([^)]+)\)$/.exec(transform)?.[1]?.split(",")[4];
  const plain = /^translateX\((-?[\d.]+)px\)$/.exec(transform)?.[1];
  const value = Number(matrix ?? plain ?? 0);
  return Number.isFinite(value) ? value : 0;
}

function createTabSlide(): TabSlide {
  /** Where the strip was when the drag under way found it; `null` with no drag. */
  let base: number | null = null;
  let restTimer: ReturnType<typeof setTimeout> | null = null;

  const strip = () => document.querySelector<HTMLElement>(STRIP);
  const pitch = (element: HTMLElement) => element.clientWidth + TAB_PANEL_GAP_PX;

  function stopTimer() {
    if (restTimer !== null) clearTimeout(restTimer);
    restTimer = null;
  }

  function place(element: HTMLElement, x: number) {
    element.style.transition = "none";
    if (x === 0) element.style.removeProperty("transform");
    else element.style.transform = `translateX(${x}px)`;
  }

  function move(element: HTMLElement) {
    element.setAttribute(MOVING_ATTRIBUTE, "");
    useTabCanvasStore.getState().setMoving(true);
  }

  /** Leaves no transform, and no transition, on the canvas. */
  function rest() {
    stopTimer();
    base = null;
    const element = strip();
    element?.style.removeProperty("transform");
    element?.style.removeProperty("transition");
    element?.removeAttribute(MOVING_ATTRIBUTE);
    useTabCanvasStore.getState().setMoving(false);
  }

  /** Runs the strip from where it is drawn to the open tab. */
  function settle(element: HTMLElement) {
    stopTimer();
    element.style.transition = `transform ${TAB_SLIDE_MS}ms ease-out`;
    element.style.removeProperty("transform");
    restTimer = setTimeout(rest, TAB_SLIDE_MS);
  }

  return {
    follow(offset) {
      const element = strip();
      if (element === null || prefersReducedMotion()) return;
      if (base === null) {
        // A drag may begin while the canvas is settling, and takes it from where it is. At rest
        // nothing is read, so no style is recalculated on the way.
        base = element.hasAttribute(MOVING_ATTRIBUTE) ? translationOf(element) : 0;
        stopTimer();
        move(element);
      }
      const limit = pitch(element);
      place(element, Math.max(-limit, Math.min(limit, base + offset)));
    },

    springBack() {
      const element = strip();
      base = null;
      if (element === null || !element.hasAttribute(MOVING_ATTRIBUTE)) return;
      if (translationOf(element) === 0) rest();
      else settle(element);
    },

    slide(delta, change) {
      const element = strip();
      if (element === null || prefersReducedMotion()) {
        change();
        return;
      }
      const from = translationOf(element);
      base = null;
      move(element);
      // The new tab's panel takes the middle at once; the strip is put back where it was drawn.
      flushSync(change);
      place(element, from + delta * pitch(element));
      // Read, so the browser takes the place as where the transition starts.
      void element.offsetWidth;
      settle(element);
    },

    rest,
  };
}

export function useTabSlide(): TabSlide {
  const [tabSlide] = useState(createTabSlide);
  useEffect(() => tabSlide.rest, [tabSlide]);
  return tabSlide;
}
