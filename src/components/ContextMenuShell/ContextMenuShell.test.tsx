import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import ContextMenuShell from "./ContextMenuShell";
import { PHONE_LAYOUT_QUERY } from "@/hooks/use-media-query";
import { useInputCaptureStore } from "@/stores/use-input-capture-store";
import { dismissTopSheet } from "@/utils/dismiss-sheet";

const ITEM = "item";
const OUTSIDE = "outside";

function draw() {
  const onClose = vi.fn();
  const beneath = { click: vi.fn(), mouseDown: vi.fn(), contextMenu: vi.fn() };
  const item = vi.fn();
  render(
    // The parent stands for whatever React tree the menu is drawn from: a portal's events still
    // bubble to it.
    <div onClick={beneath.click} onMouseDown={beneath.mouseDown} onContextMenu={beneath.contextMenu}>
      <ContextMenuShell x={10} y={20} onClose={onClose}>
        <button type="button" role="menuitem" onClick={item}>{ITEM}</button>
      </ContextMenuShell>
      <button type="button">{OUTSIDE}</button>
    </div>,
  );
  return { onClose, beneath, item };
}

describe("ContextMenuShell on a phone", () => {
  beforeEach(() => {
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query === PHONE_LAYOUT_QUERY,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    }));
  });
  afterEach(() => { vi.unstubAllGlobals(); });

  const backdrop = () => screen.getByRole("dialog");

  it("closes on a tap on its backdrop, which reaches nothing beneath", () => {
    const { onClose, beneath } = draw();
    fireEvent.mouseDown(backdrop());
    // Not yet: a backdrop gone before the click would let the click through.
    expect(onClose).not.toHaveBeenCalled();
    fireEvent.contextMenu(backdrop());
    fireEvent.click(backdrop());
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(beneath.click).not.toHaveBeenCalled();
    expect(beneath.mouseDown).not.toHaveBeenCalled();
    expect(beneath.contextMenu).not.toHaveBeenCalled();
  });

  it("does not close on a tap on an item, which runs", () => {
    const { onClose, item } = draw();
    fireEvent.mouseDown(screen.getByRole("menuitem"));
    fireEvent.click(screen.getByRole("menuitem"));
    expect(item).toHaveBeenCalledTimes(1);
    expect(onClose).not.toHaveBeenCalled();
  });

  it("closes on Android's back", () => {
    const { onClose } = draw();
    act(() => { expect(dismissTopSheet()).toBe(true); });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("keeps the view's keys off while it is open, as the other sheets do", () => {
    draw();
    expect(useInputCaptureStore.getState().captors.size).toBe(1);
  });
});

describe("ContextMenuShell on a desktop", () => {
  it("draws no backdrop and closes on a mouse press outside", () => {
    const { onClose } = draw();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    fireEvent.mouseDown(screen.getByRole("menuitem"));
    expect(onClose).not.toHaveBeenCalled();
    fireEvent.mouseDown(screen.getByText(OUTSIDE));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("closes on Escape and captures no keys", () => {
    const { onClose } = draw();
    fireEvent.keyDown(window, { key: "Escape", code: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(useInputCaptureStore.getState().captors.size).toBe(0);
  });
});
