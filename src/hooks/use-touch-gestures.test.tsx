import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render } from "@testing-library/react";
import { useRef } from "react";
import { useTouchGestures, type TouchGestureHandlers } from "./use-touch-gestures";

function handlers(overrides: Partial<TouchGestureHandlers> = {}): TouchGestureHandlers {
  return {
    onTap: vi.fn(),
    onDoubleTap: vi.fn(),
    onLongPress: vi.fn(),
    onFlickUp: vi.fn(),
    onSwipe: vi.fn(),
    defersTap: () => false,
    ...overrides,
  };
}

function drag() {
  return { start: vi.fn(), move: vi.fn(), end: vi.fn() };
}

function Surface({ on, onQuickMenu }: { on: TouchGestureHandlers; onQuickMenu: (x: number, y: number) => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useTouchGestures(ref, on, { idAttribute: "data-row-id", enabled: true });
  return (
    <div ref={ref}>
      <div data-row-id="task-1" data-testid="row" onContextMenu={(e) => onQuickMenu(e.clientX, e.clientY)} />
    </div>
  );
}

function mount(on: TouchGestureHandlers = handlers()) {
  const menu = vi.fn();
  const view = render(<Surface on={on} onQuickMenu={menu} />);
  const row = view.getByTestId("row");
  const at = (y: number, x = 100) => ({ target: row, clientX: x, clientY: y });
  return {
    on,
    menu,
    down: () => fireEvent.touchStart(row, { touches: [at(300)] }),
    /** Returns whether the browser was left free to scroll. */
    move: (y: number, x?: number) => fireEvent.touchMove(row, { touches: [at(y, x)] }),
    up: (y: number, x?: number) => fireEvent.touchEnd(row, { touches: [], changedTouches: [at(y, x)] }),
    cancel: () => fireEvent.touchCancel(row, { touches: [] }),
    /** The webview's own long-press, raised while the finger is down. */
    browserLongPress: () => fireEvent.contextMenu(row, { clientX: 100, clientY: 300 }),
  };
}

const wait = (ms: number) => act(() => { vi.advanceTimersByTime(ms); });

beforeEach(() => { vi.useFakeTimers(); });
afterEach(() => { vi.useRealTimers(); });

describe("a flick up without a hold", () => {
  it.each([20, 150, 600])("is the browser's scroll, %i ms long", (ms) => {
    const finger = mount();
    finger.down();
    wait(ms / 2);
    expect(finger.move(270)).toBe(true);
    wait(ms / 2);
    expect(finger.move(240)).toBe(true);
    finger.up(240);
    expect(finger.on.onFlickUp).not.toHaveBeenCalled();
    expect(finger.on.onLongPress).not.toHaveBeenCalled();
    expect(finger.menu).not.toHaveBeenCalled();
  });
});

describe("a hold then a flick up", () => {
  it("opens the editor once, without the menu and without scrolling", () => {
    const finger = mount();
    finger.down();
    wait(450);
    finger.browserLongPress();
    wait(400);
    // Inside the slop, and already held back: the first move uncancelled would start the scroll.
    expect(finger.move(295)).toBe(false);
    expect(finger.move(270)).toBe(false);
    wait(100);
    expect(finger.move(220)).toBe(false);
    finger.up(220);
    wait(1000);
    expect(finger.on.onFlickUp).toHaveBeenCalledTimes(1);
    expect(finger.on.onFlickUp).toHaveBeenCalledWith("task-1", expect.anything());
    expect(finger.on.onLongPress).not.toHaveBeenCalled();
    expect(finger.menu).not.toHaveBeenCalled();
  });
});

describe("a hold lifted without moving", () => {
  it("opens the quick action menu at the lift, where the browser asked for it", () => {
    const finger = mount();
    finger.down();
    wait(500);
    finger.browserLongPress();
    expect(finger.menu).not.toHaveBeenCalled();
    finger.up(300);
    expect(finger.menu).toHaveBeenCalledTimes(1);
    expect(finger.menu).toHaveBeenCalledWith(100, 300);
    expect(finger.on.onLongPress).toHaveBeenCalledWith("task-1");
    expect(finger.on.onFlickUp).not.toHaveBeenCalled();
  });

  it("counts the browser's own long-press as the hold when that comes first", () => {
    const finger = mount();
    finger.down();
    wait(420);
    finger.browserLongPress();
    finger.up(300);
    expect(finger.menu).toHaveBeenCalledTimes(1);
    expect(finger.on.onLongPress).toHaveBeenCalledWith("task-1");
    expect(finger.on.onTap).not.toHaveBeenCalled();
  });
});

describe("a hold then some other move", () => {
  function opensNothing(finger: ReturnType<typeof mount>) {
    expect(finger.on.onFlickUp).not.toHaveBeenCalled();
    expect(finger.on.onLongPress).not.toHaveBeenCalled();
    expect(finger.on.onSwipe).not.toHaveBeenCalled();
    expect(finger.on.onTap).not.toHaveBeenCalled();
    expect(finger.menu).not.toHaveBeenCalled();
  }

  it.each([
    ["sideways", 300, 220, 100],
    ["down", 370, 100, 100],
    ["a slow drag up", 220, 100, 600],
    ["a long way up", 80, 100, 100],
  ])("opens nothing: %s", (_name, y, x, ms) => {
    const finger = mount();
    finger.down();
    wait(500);
    finger.browserLongPress();
    finger.move((300 + y) / 2, (100 + x) / 2);
    wait(ms);
    finger.move(y, x);
    finger.up(y, x);
    opensNothing(finger);
  });

  it.each([[300], [260]])("opens nothing: up and back to %i", (back) => {
    const finger = mount();
    finger.down();
    wait(500);
    finger.browserLongPress();
    finger.move(200);
    wait(50);
    finger.move(back);
    finger.up(back);
    opensNothing(finger);
  });

  it("opens nothing when the browser takes the touch after all", () => {
    const finger = mount();
    finger.down();
    wait(500);
    finger.browserLongPress();
    finger.move(250);
    finger.cancel();
    opensNothing(finger);
  });
});

describe("where holding and moving drags", () => {
  it("keeps the move for the drag: no flick, no menu", () => {
    const holdDrag = drag();
    const finger = mount(handlers({ holdDrag }));
    finger.down();
    wait(500);
    finger.browserLongPress();
    expect(finger.move(240)).toBe(false);
    finger.up(240);
    expect(holdDrag.start).toHaveBeenCalledWith("task-1", 100, 300);
    expect(holdDrag.end).toHaveBeenCalledWith(100, 240);
    expect(finger.on.onFlickUp).not.toHaveBeenCalled();
    expect(finger.menu).not.toHaveBeenCalled();
  });

  it("still opens the menu on a hold lifted in place", () => {
    const holdDrag = drag();
    const finger = mount(handlers({ holdDrag }));
    finger.down();
    wait(500);
    finger.browserLongPress();
    finger.up(300);
    expect(finger.menu).toHaveBeenCalledTimes(1);
    expect(holdDrag.start).not.toHaveBeenCalled();
  });
});

describe("followed rows (the node search)", () => {
  const follow = () => ({ slide: vi.fn(), hold: vi.fn() });

  it("leaves the browser's long-press and a held row's small moves alone", () => {
    const finger = mount(handlers({ follow: follow() }));
    finger.down();
    wait(500);
    finger.browserLongPress();
    expect(finger.menu).toHaveBeenCalledTimes(1);
    expect(finger.move(295)).toBe(true);
    finger.up(295);
    expect(finger.on.onLongPress).toHaveBeenCalledWith("task-1");
  });

  it("opens a held row that moved sideways, as before", () => {
    const finger = mount(handlers({ follow: follow() }));
    finger.down();
    wait(500);
    finger.move(300, 140);
    finger.up(300, 140);
    expect(finger.on.onLongPress).toHaveBeenCalledWith("task-1");
  });
});
