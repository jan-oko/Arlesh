import { act, fireEvent } from "@testing-library/react";
import { vi } from "vitest";
import { TOUCH_ONLY_QUERY, TOUCH_QUERY } from "@/hooks/use-media-query";
import { LONG_PRESS_MS } from "@/utils/touch/gestures";

/** Makes the platform a touch-only one, the phone's, until `vi.unstubAllGlobals`. */
export function stubTouchOnly(): void {
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: query === TOUCH_ONLY_QUERY || query === TOUCH_QUERY,
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  }));
}

type Point = [x: number, y: number];

const at = (element: Element, [clientX, clientY]: Point) => ({ target: element, clientX, clientY });

export const fingerDown = (element: Element, point: Point = [100, 100]) =>
  fireEvent.touchStart(element, { touches: [at(element, point)] });

export const fingerTo = (element: Element, point: Point) =>
  fireEvent.touchMove(element, { touches: [at(element, point)] });

export const fingerUp = (element: Element, point: Point = [100, 100]) =>
  fireEvent.touchEnd(element, { touches: [], changedTouches: [at(element, point)] });

/** A finger down, moved `dx`, `dy` and lifted there. */
export function swipe(element: Element, dx: number, dy = 0): void {
  fingerDown(element);
  fingerTo(element, [100 + dx, 100 + dy]);
  fingerUp(element, [100 + dx, 100 + dy]);
}

/** Lets the long-press time pass under a finger that is down (fake timers). */
export const holdStill = () => act(() => { vi.advanceTimersByTime(LONG_PRESS_MS); });
