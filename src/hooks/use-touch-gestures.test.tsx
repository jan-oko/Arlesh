import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render } from "@testing-library/react";
import { useRef } from "react";
import { useTouchGestures, type TouchGestureHandlers } from "./use-touch-gestures";

function handlers(overrides: Partial<TouchGestureHandlers> = {}): TouchGestureHandlers {
  return {
    onTap: vi.fn(),
    onDoubleTap: vi.fn(),
    onLongPress: vi.fn(),
    onSwipe: vi.fn(),
    defersTap: () => false,
    ...overrides,
  };
}

function Surface({ on, onQuickMenu }: { on: TouchGestureHandlers; onQuickMenu: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useTouchGestures(ref, on, { idAttribute: "data-row-id", enabled: true });
  return (
    <div ref={ref}>
      <div data-row-id="task-1" data-testid="row" onContextMenu={(e) => { e.preventDefault(); onQuickMenu(); }} />
    </div>
  );
}

function mount() {
  const on = handlers();
  const menu = vi.fn();
  const row = render(<Surface on={on} onQuickMenu={menu} />).getByTestId("row");
  const at = (y: number) => ({ target: row, clientX: 100, clientY: y });
  return {
    on,
    menu,
    down: () => fireEvent.touchStart(row, { touches: [at(300)] }),
    /** Returns whether the browser was left free to scroll. */
    move: (y: number) => fireEvent.touchMove(row, { touches: [at(y)] }),
    /** Returns whether the browser was left free to click. */
    up: (y: number) => fireEvent.touchEnd(row, { touches: [], changedTouches: [at(y)] }),
    /** The webview's own long-press, raised while the finger is down. */
    browserLongPress: () => fireEvent.contextMenu(row, { clientX: 100, clientY: 300 }),
  };
}

const wait = (ms: number) => act(() => { vi.advanceTimersByTime(ms); });

beforeEach(() => { vi.useFakeTimers(); });
afterEach(() => { vi.useRealTimers(); });

describe("a move up on a node", () => {
  it.each([20, 150, 600])("is the browser's scroll and nothing else, %i ms long", (ms) => {
    const finger = mount();
    finger.down();
    wait(ms / 2);
    expect(finger.move(270)).toBe(true);
    wait(ms / 2);
    expect(finger.move(240)).toBe(true);
    expect(finger.up(240)).toBe(true);
    wait(1000);
    expect(finger.on.onTap).not.toHaveBeenCalled();
    expect(finger.on.onLongPress).not.toHaveBeenCalled();
    expect(finger.menu).not.toHaveBeenCalled();
  });
});

describe("a long-press", () => {
  it.each([420, 600])("opens the menu once, with the finger down, asked at %i ms; the lift does nothing more", (ms) => {
    const finger = mount();
    finger.down();
    wait(ms);
    finger.browserLongPress();
    expect(finger.menu).toHaveBeenCalledTimes(1);
    // Cancelled: no click lands on the menu or on what is beneath it.
    expect(finger.up(300)).toBe(false);
    wait(1000);
    expect(finger.menu).toHaveBeenCalledTimes(1);
    expect(finger.on.onLongPress).toHaveBeenCalledWith("task-1");
    expect(finger.on.onTap).not.toHaveBeenCalled();
  });

  it("does not count the webview's asking once the finger has moved away", () => {
    const finger = mount();
    finger.down();
    wait(420);
    finger.browserLongPress();
    finger.move(240);
    finger.up(240);
    expect(finger.on.onLongPress).not.toHaveBeenCalled();
  });
});
