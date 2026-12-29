import { useState } from "react";
import { flushSync } from "react-dom";
import { prefersReducedMotion } from "@/utils/prefers-reduced-motion";
import { TAB_SLIDE_MS } from "@/utils/touch/gestures";
import "@/styles/tab-slide.css";

/** The area between the top and bottom bars: what moves with a tab swipe. */
const VIEW_AREA = "[data-tab-view]";

/** Moves the view area as the bars are swiped (`docs/spec/touch.md`). */
export interface TabSlide {
  /** Puts the view `offset` pixels aside, under the finger. */
  follow: (offset: number) => void;
  /** Takes it back to its place. */
  springBack: () => void;
  /**
   * Changes the tab by running `change`, sliding the old view out and the new one in, from where
   * the finger left off. `delta` is `1` for the next tab. The change never waits for the slide.
   */
  slide: (delta: 1 | -1, change: () => void) => void;
}

function createTabSlide(): TabSlide {
  let offset = 0;
  let springTimer: ReturnType<typeof setTimeout> | null = null;
  let running: ViewTransition | null = null;

  const viewArea = () => document.querySelector<HTMLElement>(VIEW_AREA);

  /** Leaves no transform, and no transition, on the view. */
  function rest() {
    if (springTimer !== null) clearTimeout(springTimer);
    springTimer = null;
    offset = 0;
    viewArea()?.style.removeProperty("transform");
    viewArea()?.style.removeProperty("transition");
  }

  // A view being slid is a picture that cannot be touched: a new touch ends the slide at once.
  const skip = () => running?.skipTransition();

  function finish(transition: ViewTransition) {
    if (running !== transition) return;
    running = null;
    window.removeEventListener("pointerdown", skip, true);
    delete document.documentElement.dataset.tabSlide;
    document.documentElement.style.removeProperty("--tab-slide-from");
  }

  return {
    follow(next) {
      const view = viewArea();
      if (view === null || prefersReducedMotion()) return;
      rest();
      offset = next;
      if (next !== 0) view.style.transform = `translateX(${next}px)`;
    },

    springBack() {
      const view = viewArea();
      if (view === null || offset === 0) return;
      offset = 0;
      view.style.transition = `transform ${TAB_SLIDE_MS}ms ease-out`;
      view.style.removeProperty("transform");
      springTimer = setTimeout(rest, TAB_SLIDE_MS);
    },

    slide(delta, change) {
      const from = offset;
      // Before the old view is pictured: the slide's own keyframes start from `from`.
      rest();
      if (prefersReducedMotion() || typeof document.startViewTransition !== "function") {
        change();
        return;
      }
      const root = document.documentElement;
      root.dataset.tabSlide = delta === 1 ? "next" : "previous";
      root.style.setProperty("--tab-slide-from", `${from}px`);
      root.style.setProperty("--tab-slide-duration", `${TAB_SLIDE_MS}ms`);
      // The browser pictures the old view, then runs the change, and slides once it can be painted.
      const transition = document.startViewTransition(() => flushSync(change));
      running = transition;
      window.addEventListener("pointerdown", skip, true);
      // A skipped transition rejects `ready`, which is no error here.
      void transition.ready.catch(() => undefined);
      void transition.finished.finally(() => finish(transition));
    },
  };
}

export function useTabSlide(): TabSlide {
  const [tabSlide] = useState(createTabSlide);
  return tabSlide;
}
