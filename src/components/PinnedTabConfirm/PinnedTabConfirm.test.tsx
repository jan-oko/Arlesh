import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import TabStrip from "@/components/TabStrip/TabStrip";
import { reloadTabs, useTabsStore } from "@/stores/use-tabs-store";
import { usePinCloseStore } from "@/stores/use-pin-close-store";
import { useInputCaptureStore } from "@/stores/use-input-capture-store";
import { freshTabState } from "@/stores/tab-persistence";
import { closeWindow } from "@/api/window";
import { dismissTopSheet } from "@/utils/dismiss-sheet";
import PinnedTabConfirm from "./PinnedTabConfirm";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, values?: { name?: string }) =>
      [key.replace(/^\w+:/, ""), values?.name].filter((part) => part !== undefined).join(" "),
  }),
}));
vi.mock("@/api/window", async () => (await import("@/test/window-api-mock")).windowApi());
vi.mock("@/api/board", () => ({
  sendTabToWindow: vi.fn(() => Promise.resolve()),
  claimTab: vi.fn(() => Promise.resolve()),
  onTabClaimed: vi.fn(() => Promise.resolve(() => {})),
}));

const mockCloseWindow = vi.mocked(closeWindow);
const strip = () => useTabsStore.getState();
const labels = () => screen.getAllByRole("tab").map((tab) => tab.textContent);
const dialog = () => screen.queryByRole("dialog");
const tabElement = (name: string) => screen.getByRole("tab", { name }).parentElement ?? document.body;

/** "Inbox" (pinned) and "CODE", both labelled, CODE open. */
function pinnedAndAnother(): string {
  const first = strip().activeTabId;
  strip().renameTab(first, "Inbox");
  strip().setPinned(first, true);
  strip().openTab(freshTabState("project-1"));
  strip().renameTab(strip().activeTabId, "CODE");
  return first;
}

function draw(): void {
  render(<><TabStrip /><PinnedTabConfirm /></>);
}

function chooseFromMenu(tab: string, item: string): void {
  fireEvent.contextMenu(tabElement(tab));
  fireEvent.click(screen.getByRole("menuitem", { name: item }));
}

beforeEach(() => {
  localStorage.clear();
  reloadTabs();
  usePinCloseStore.getState().dismiss();
  mockCloseWindow.mockClear();
});

describe("a pinned tab in the strip", () => {
  it("stands first, with a pin where the x would be", () => {
    pinnedAndAnother();
    draw();

    expect(labels()).toEqual(["Inbox", "CODE"]);
    expect(within(tabElement("Inbox")).getByRole("img", { name: "tabPinned" })).toBeInTheDocument();
    expect(within(tabElement("Inbox")).queryByRole("button", { name: "closeTab" })).not.toBeInTheDocument();
    expect(within(tabElement("CODE")).queryByRole("img")).not.toBeInTheDocument();
  });

  it("is pinned and unpinned from the right-click menu", () => {
    pinnedAndAnother();
    draw();

    chooseFromMenu("CODE", "pinTab");
    expect(strip().tabs.map((tab) => tab.pinned)).toEqual([true, true]);

    chooseFromMenu("Inbox", "unpinTab");
    expect(labels()).toEqual(["CODE", "Inbox"]);
    expect(strip().tabs.map((tab) => tab.pinned)).toEqual([true, false]);
  });

  it.each([
    ["a middle click", () => { fireEvent(tabElement("Inbox"), new MouseEvent("auxclick", { button: 1, bubbles: true })); }],
    ["Close tab in the menu", () => { chooseFromMenu("Inbox", "closeTab"); }],
  ])("asks before closing on %s, and Cancel keeps it", (_way, close) => {
    pinnedAndAnother();
    draw();

    close();
    expect(screen.getByRole("dialog", { name: "pinnedCloseHeading Inbox" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "cancel" }));

    expect(dialog()).not.toBeInTheDocument();
    expect(strip().tabs).toHaveLength(2);
  });

  it("closes once confirmed", () => {
    pinnedAndAnother();
    draw();

    chooseFromMenu("Inbox", "closeTab");
    fireEvent.click(screen.getByRole("button", { name: "pinnedCloseConfirm" }));

    expect(dialog()).not.toBeInTheDocument();
    expect(labels()).toEqual(["CODE"]);
  });

  it("closes the window once confirmed on its last tab", () => {
    strip().setPinned(strip().activeTabId, true);
    draw();

    chooseFromMenu("tabWholeTree", "closeTab");
    expect(mockCloseWindow).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "pinnedCloseConfirm" }));

    expect(mockCloseWindow).toHaveBeenCalledOnce();
  });

  it("holds the keyboard while it asks, and Android's back answers Cancel", () => {
    pinnedAndAnother();
    draw();

    chooseFromMenu("Inbox", "closeTab");
    expect(useInputCaptureStore.getState().captors.size).toBe(1);
    act(() => { dismissTopSheet(); });

    expect(dialog()).not.toBeInTheDocument();
    expect(strip().tabs).toHaveLength(2);
  });

  it("drops the question when the tab leaves while it is up", () => {
    const pinned = pinnedAndAnother();
    draw();
    chooseFromMenu("Inbox", "closeTab");

    act(() => { strip().closeTab(pinned); });

    expect(dialog()).not.toBeInTheDocument();
    expect(usePinCloseStore.getState().tabId).toBeNull();
  });
});
