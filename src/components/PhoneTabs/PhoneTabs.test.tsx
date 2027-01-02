import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import ActiveTab from "@/components/ActiveTab/ActiveTab";
import { TabStoresContext } from "@/stores/tab-stores-context";
import { reloadTabs, useTabsStore } from "@/stores/use-tabs-store";
import { useTabListStore } from "@/stores/use-tab-list-store";
import { useCommandSurfaceStore } from "@/stores/use-command-surface-store";
import { useFullscreenStore } from "@/stores/use-fullscreen-store";
import { useSelectionSurfaceStore } from "@/stores/use-selection-surface-store";
import { PHONE_LAYOUT_QUERY, TOUCH_ONLY_QUERY, TOUCH_QUERY } from "@/hooks/use-media-query";
import { LONG_PRESS_MS } from "@/utils/touch/gestures";
import { dismissTopSheet } from "@/utils/dismiss-sheet";
import { surfaceCommand } from "@/test/surface-command";
import { SCROLL_TICK_MS } from "@/utils/touch/edge-scroll";
import PinnedTabConfirm from "@/components/PinnedTabConfirm/PinnedTabConfirm";
import { usePinCloseStore } from "@/stores/use-pin-close-store";

const PORTRAIT_QUERY = "(orientation: portrait)";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, values?: { name?: string; count?: number }) =>
      [key.replace(/^\w+:/, ""), values?.name, values?.count].filter((part) => part !== undefined).join(" "),
  }),
}));
vi.mock("@/components/FilterChips/FilterChips", () => ({ default: () => null }));
vi.mock("@/components/TopBar/AgentStatus", () => ({ default: () => null }));
vi.mock("@/components/MindmapView/MindmapView", () => ({ default: () => <div data-testid="mindmap-view" /> }));
vi.mock("@/components/ListView/ListView", () => ({ default: () => <div data-testid="list-view" /> }));
vi.mock("@/components/ZenView/ZenView", () => ({ default: () => <div data-testid="zen-view" /> }));
vi.mock("@/hooks/use-global-hotkeys", () => ({ useGlobalHotkeys: () => undefined }));
vi.mock("@/hooks/use-two-finger-preset", () => ({ useTwoFingerPreset: () => undefined }));
vi.mock("@/api/window", () => ({ closeWindow: vi.fn(), openBoardWindow: vi.fn(), focusBoardWindow: vi.fn() }));
vi.mock("@/api/board", () => ({ sendTabToWindow: vi.fn() }));

/** The app's root around the active tab, as `App` draws it. */
function Phone() {
  const stores = useTabsStore((s) => s.tabs.find((tab) => tab.id === s.activeTabId)?.stores);
  if (stores === undefined) return null;
  return <TabStoresContext.Provider value={stores}><ActiveTab /></TabStoresContext.Provider>;
}

function strip() {
  return useTabsStore.getState();
}

function tabAt(index: number) {
  const tab = strip().tabs[index];
  if (tab === undefined) throw new Error(`no tab at ${index}`);
  return tab;
}

function activeIndex(): number {
  return strip().tabs.findIndex((tab) => tab.id === strip().activeTabId);
}

/** Roots a tab in a subtree, with the chain its view would have published. */
function root(index: number, title: string): void {
  const tab = tabAt(index);
  tab.stores.mindmap.setState({
    subtreeRootId: `node-${title}`,
    subtreeNav: { currentTitle: title, ancestors: [{ id: null, title: "appName" }] },
  });
  strip().setTabTitle(tab.id, title);
}

/** Three tabs: a named one at the root, a named one in a subtree (active), an unnamed one. */
function threeTabs(): void {
  strip().openTab();
  strip().openTab();
  strip().renameTab(tabAt(0).id, "Today");
  strip().renameTab(tabAt(1).id, "Weekend jobs");
  root(1, "Garden");
  root(2, "Kitchen");
  tabAt(0).stores.view.getState().setView("zen");
  tabAt(1).stores.view.getState().setView("list");
  tabAt(2).stores.view.getState().setView("mindmap");
  tabAt(1).stores.listFilter.getState().setPreset("unblock");
  strip().activateAt(1);
}

const control = () => screen.getByRole("button", { name: /^tabs(Open|Count)/ });
const sheet = () => screen.getByRole("dialog", { name: "tabsTitle" });
const rowButton = (label: string) => {
  const found = within(sheet()).getAllByRole("button").find((button) => button.querySelector("b")?.textContent === label);
  if (found === undefined) throw new Error(`no row ${label}`);
  return found;
};

function openList(): void {
  fireEvent.click(control());
}

/** Holds a tab's row and picks Rename from the menu that opens. */
function holdRename(label: string): void {
  hold(rowButton(label));
  fireEvent.click(within(sheet()).getByRole("button", { name: "tabsRename" }));
}

/** A long-press and lift on a row, as a finger makes it. Returns whether the lift kept its click. */
function hold(element: Element): boolean {
  fireEvent.pointerDown(element, { pointerId: 1, clientX: 10, clientY: 10 });
  act(() => { vi.advanceTimersByTime(LONG_PRESS_MS); });
  fireEvent.pointerUp(element, { pointerId: 1, clientX: 10, clientY: 10 });
  return fireEvent.touchEnd(element);
}

const finger = (x: number, y: number) => ({ clientX: x, clientY: y });

/** One finger down on `element`, moved by (dx, dy) and lifted. Returns whether the lift kept its click. */
function swipe(element: Element, dx: number, dy: number): boolean {
  fireEvent.touchStart(element, { touches: [finger(200, 600)], changedTouches: [finger(200, 600)] });
  fireEvent.touchMove(element, { touches: [finger(200 + dx, 600 + dy)], changedTouches: [finger(200 + dx, 600 + dy)] });
  let kept = true;
  act(() => { kept = fireEvent.touchEnd(element, { touches: [], changedTouches: [finger(200 + dx, 600 + dy)] }); });
  return kept;
}

const navButton = () => screen.getByRole("button", { name: "navList" });

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: [TOUCH_QUERY, TOUCH_ONLY_QUERY, PHONE_LAYOUT_QUERY, PORTRAIT_QUERY].includes(query),
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  }));
  localStorage.clear();
  reloadTabs();
  useTabListStore.setState({ isOpen: false, menuId: null });
  usePinCloseStore.getState().dismiss();
  useFullscreenStore.setState({ isFullscreen: false });
  useCommandSurfaceStore.setState({ tables: new Map(), revision: 0 });
  useSelectionSurfaceStore.setState({ kinds: [] });
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe("the tabs control in the phone's top bar", () => {
  it("is the icon alone with one tab, with no number and no name line", () => {
    strip().renameTab(tabAt(0).id, "Today");
    render(<Phone />);
    expect(control()).toHaveAccessibleName("tabsOpen");
    expect(control()).toHaveTextContent(/^$/);
    expect(screen.queryByText("Today")).not.toBeInTheDocument();
  });

  it("counts several tabs and shows the open tab's own name", () => {
    threeTabs();
    render(<Phone />);
    expect(control()).toHaveAccessibleName("tabsCount 3");
    expect(control()).toHaveTextContent("3");
    expect(screen.getByText("Weekend jobs")).toBeInTheDocument();
  });

  it("shows no name line for a tab with no name of its own", () => {
    threeTabs();
    strip().activateAt(2);
    render(<Phone />);
    expect(screen.queryByTestId("tab-name")).not.toBeInTheDocument();
  });

  it("stands after the whole chain in landscape", () => {
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: [TOUCH_QUERY, TOUCH_ONLY_QUERY].includes(query),
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    }));
    threeTabs();
    render(<Phone />);
    const here = screen.getByText("Garden");
    expect(here.compareDocumentPosition(control()) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
  });

  it("stands after the title at the board's root too, and leaves the breadcrumb's taps alone", () => {
    threeTabs();
    render(<Phone />);
    fireEvent.click(screen.getByRole("button", { name: "Garden" }));
    expect(screen.getByRole("menu")).toBeInTheDocument();
    act(() => { strip().activateAt(0); });
    const heading = screen.getByRole("heading", { name: "appName" });
    expect(heading.compareDocumentPosition(control()) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
  });
});

describe("the tab list", () => {
  beforeEach(threeTabs);

  it("lists each tab by name or root, with root, view and preset beneath, the open one marked", () => {
    render(<Phone />);
    openList();
    expect(rowButton("Today")).toHaveTextContent("appName · navZen · preset.do");
    expect(rowButton("Weekend jobs")).toHaveTextContent("Garden · navList · preset.unblock");
    expect(rowButton("Kitchen")).toHaveTextContent(/^KitchennavMap · preset.plan$/);
    expect(rowButton("Weekend jobs")).toHaveAttribute("aria-current", "true");
    expect(rowButton("Today")).not.toHaveAttribute("aria-current");
    expect(within(sheet()).getByText("tabsHint")).toBeInTheDocument();
  });

  it("switches on a tap, closes, and brings back that tab's own view", () => {
    render(<Phone />);
    expect(screen.getByTestId("list-view")).toBeInTheDocument();
    openList();
    fireEvent.click(rowButton("Today"));
    expect(activeIndex()).toBe(0);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByTestId("zen-view")).toBeInTheDocument();
    openList();
    fireEvent.click(rowButton("Weekend jobs"));
    expect(screen.getByTestId("list-view")).toBeInTheDocument();
  });

  it("closes a tab from its x, and offers none on the last one", () => {
    render(<Phone />);
    openList();
    fireEvent.click(within(sheet()).getByRole("button", { name: "tabsClose Today" }));
    fireEvent.click(within(sheet()).getByRole("button", { name: "tabsClose Kitchen" }));
    expect(strip().tabs).toHaveLength(1);
    expect(within(sheet()).queryByRole("button", { name: /^tabsClose/ })).not.toBeInTheDocument();
  });

  it("opens a new tab here, as Ctrl+T does, and closes", () => {
    render(<Phone />);
    openList();
    fireEvent.click(within(sheet()).getByRole("button", { name: "tabsNew" }));
    expect(strip().tabs).toHaveLength(4);
    expect(activeIndex()).toBe(2);
    expect(tabAt(2).stores.mindmap.getState().subtreeRootId).toBe("node-Garden");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("closes when full screen begins", () => {
    render(<Phone />);
    openList();
    act(() => { useFullscreenStore.getState().toggle(); });
    act(() => { useFullscreenStore.getState().toggle(); });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});

describe("renaming from the tab list", () => {
  beforeEach(() => {
    threeTabs();
    render(<Phone />);
    openList();
  });

  const field = () => within(sheet()).getByRole("textbox", { name: "tabName" });

  it("opens the tab menu when a held finger lifts, and Rename there gives a focused, selected field", () => {
    const row = rowButton("Today");
    fireEvent.pointerDown(row, { pointerId: 1 });
    act(() => { vi.advanceTimersByTime(LONG_PRESS_MS); });
    expect(within(sheet()).queryByRole("button", { name: "tabsRename" })).not.toBeInTheDocument();
    fireEvent.pointerUp(row, { pointerId: 1 });
    expect(fireEvent.touchEnd(row)).toBe(false);
    expect(within(sheet()).queryByRole("textbox")).not.toBeInTheDocument();
    fireEvent.click(within(sheet()).getByRole("button", { name: "tabsRename" }));
    expect(field()).toHaveFocus();
    expect(field()).toHaveValue("Today");
    expect((field() as HTMLInputElement).selectionEnd).toBe("Today".length);
    expect(activeIndex()).toBe(1);
  });

  it("offers the derived label as the placeholder, and Done in place of the x", () => {
    holdRename("Kitchen");
    expect(field()).toHaveValue("");
    expect(field()).toHaveAttribute("placeholder", "Kitchen");
    expect(within(sheet()).getByRole("button", { name: "tabsDone" })).toBeInTheDocument();
    expect(within(sheet()).queryByRole("button", { name: "tabsClose Kitchen" })).not.toBeInTheDocument();
  });

  it("does nothing on a press that drifts", () => {
    const row = rowButton("Today");
    fireEvent.pointerDown(row, { pointerId: 1, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(row, { pointerId: 1, clientX: 10, clientY: 60 });
    act(() => { vi.advanceTimersByTime(LONG_PRESS_MS); });
    fireEvent.touchEnd(row);
    expect(within(sheet()).queryByRole("button", { name: "tabsRename" })).not.toBeInTheDocument();
  });

  it.each([
    ["Done", () => fireEvent.click(within(sheet()).getByRole("button", { name: "tabsDone" }))],
    ["the keyboard's Done", () => fireEvent.keyDown(field(), { key: "Enter" })],
    ["tapping elsewhere", () => fireEvent.blur(field())],
  ])("saves with %s", (_way, finish) => {
    holdRename("Today");
    fireEvent.change(field(), { target: { value: "Morning" } });
    finish();
    expect(tabAt(0).customTitle).toBe("Morning");
    expect(within(sheet()).queryByRole("textbox")).not.toBeInTheDocument();
    expect(rowButton("Morning")).toBeInTheDocument();
  });

  it("takes the name off when emptied", () => {
    holdRename("Today");
    fireEvent.change(field(), { target: { value: "  " } });
    fireEvent.keyDown(field(), { key: "Enter" });
    expect(tabAt(0).customTitle).toBeNull();
  });

  it("cancels on Android's back, leaving the list open; the next back closes it", () => {
    holdRename("Today");
    fireEvent.change(field(), { target: { value: "Morning" } });
    act(() => { dismissTopSheet(); });
    expect(tabAt(0).customTitle).toBe("Today");
    expect(within(sheet()).queryByRole("textbox")).not.toBeInTheDocument();
    act(() => { dismissTopSheet(); });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});

describe("the menu from holding a tab", () => {
  beforeEach(() => {
    threeTabs();
    render(<><Phone /><PinnedTabConfirm /></>);
    openList();
  });

  const menu = () => screen.queryByRole("group", { name: /^tabsMenu/ });
  const entries = () => within(menu() ?? document.body).getAllByRole("button").map((button) => button.textContent);
  const pick = (name: string) => fireEvent.click(within(sheet()).getByRole("button", { name }));
  const order = () => strip().tabs.map((tab) => tab.customTitle ?? tab.title);

  it("holds Rename, Pin and Close tab, under the held row, without switching or renaming", () => {
    expect(hold(rowButton("Today"))).toBe(false);
    expect(screen.getByRole("group", { name: "tabsMenu Today" })).toBeInTheDocument();
    expect(entries()).toEqual(["tabsRename", "tabsPin", "closeTab"]);
    expect(within(sheet()).queryByRole("textbox")).not.toBeInTheDocument();
    expect(activeIndex()).toBe(1);
  });

  it("leaves Close tab out for the only tab", () => {
    act(() => { strip().closeTab(tabAt(2).id); strip().closeTab(tabAt(0).id); });
    hold(rowButton("Weekend jobs"));
    expect(entries()).toEqual(["tabsRename", "tabsPin"]);
  });

  it.each([
    ["a second hold", () => { hold(rowButton("Today")); }],
    ["a tap on another row", () => { fireEvent.click(rowButton("Kitchen")); }],
    ["a tap on its own row", () => { fireEvent.click(rowButton("Today")); }],
    ["a tap on the backdrop", () => { fireEvent.click(sheet().parentElement ?? document.body); }],
    ["a tap on the title", () => { fireEvent.click(within(sheet()).getByRole("heading")); }],
    ["the new-tab button", () => { pick("tabsNew"); }],
    ["another row's x", () => { pick("tabsClose Kitchen"); }],
    ["Android's back", () => { act(() => { dismissTopSheet(); }); }],
  ])("closes on %s, which does nothing else", (_way, close) => {
    hold(rowButton("Today"));
    close();
    expect(menu()).not.toBeInTheDocument();
    expect(sheet()).toBeInTheDocument();
    expect(activeIndex()).toBe(1);
    expect(strip().tabs).toHaveLength(3);
  });

  it("moves to another row that is held", () => {
    hold(rowButton("Today"));
    hold(rowButton("Kitchen"));
    expect(screen.getByRole("group", { name: "tabsMenu Kitchen" })).toBeInTheDocument();
  });

  it("is closed when the list opens again", () => {
    hold(rowButton("Today"));
    fireEvent.click(within(sheet()).getByRole("button", { name: "sheetClose" }));
    openList();
    expect(menu()).not.toBeInTheDocument();
  });

  it("closes a tab from Close tab", () => {
    hold(rowButton("Kitchen"));
    pick("closeTab");
    expect(order()).toEqual(["Today", "Weekend jobs"]);
    expect(menu()).not.toBeInTheDocument();
  });

  it("pins a tab, which comes first with a pin and no x, and unpins it again", () => {
    hold(rowButton("Kitchen"));
    pick("tabsPin");
    expect(menu()).not.toBeInTheDocument();
    expect(order()).toEqual(["Kitchen", "Today", "Weekend jobs"]);
    expect(within(sheet()).getByRole("img", { name: "tabPinned" })).toBeInTheDocument();
    expect(within(sheet()).queryByRole("button", { name: "tabsClose Kitchen" })).not.toBeInTheDocument();
    expect(within(sheet()).getByRole("button", { name: "tabsClose Today" })).toBeInTheDocument();

    hold(rowButton("Kitchen"));
    expect(entries()).toEqual(["tabsRename", "tabsUnpin", "closeTab"]);
    pick("tabsUnpin");
    expect(within(sheet()).queryByRole("img", { name: "tabPinned" })).not.toBeInTheDocument();
  });

  it("asks before Close tab closes a pinned one; back answers Cancel and keeps the list", () => {
    act(() => { strip().setPinned(tabAt(0).id, true); });
    hold(rowButton("Today"));
    pick("closeTab");
    expect(screen.getByRole("dialog", { name: "pinnedCloseHeading Today" })).toBeInTheDocument();
    act(() => { dismissTopSheet(); });
    expect(strip().tabs).toHaveLength(3);
    expect(screen.getAllByRole("dialog")).toHaveLength(1);

    hold(rowButton("Today"));
    pick("closeTab");
    fireEvent.click(screen.getByRole("button", { name: "pinnedCloseConfirm" }));
    expect(order()).toEqual(["Weekend jobs", "Kitchen"]);
    expect(sheet()).toBeInTheDocument();
  });

  it("closes when a handle is taken", () => {
    hold(rowButton("Today"));
    fireEvent.pointerDown(within(sheet()).getByRole("button", { name: "tabsMove Kitchen" }), { pointerId: 2, clientY: 300 });
    expect(menu()).not.toBeInTheDocument();
    fireEvent.pointerUp(window, { pointerId: 2 });
  });
});

describe("swipes on the bottom bars", () => {
  beforeEach(() => {
    threeTabs();
    useSelectionSurfaceStore.setState({ kinds: ["task"] });
    useCommandSurfaceStore.setState({
      tables: new Map([["listView", [surfaceCommand("listView.createChild", "createChildRow"), surfaceCommand("mindmap.createTypedChild.task", "createChild")]]]),
      revision: 1,
    });
  });

  it("goes to the next tab leftwards and the previous rightwards", () => {
    render(<Phone />);
    expect(swipe(navButton(), -80, 0)).toBe(false);
    expect(activeIndex()).toBe(2);
    expect(screen.getByText("Kitchen")).toBeInTheDocument();
    swipe(navButton(), 80, 0);
    expect(activeIndex()).toBe(1);
  });

  it("stops at the ends", () => {
    strip().activateAt(0);
    render(<Phone />);
    swipe(screen.getByRole("button", { name: "actionMore" }), 80, 0);
    expect(activeIndex()).toBe(0);
  });

  it("opens the tab list on a swipe up, without pressing the button it began on", () => {
    render(<Phone />);
    expect(swipe(navButton(), 5, -60)).toBe(false);
    expect(sheet()).toBeInTheDocument();
  });

  it("leaves a tap alone", () => {
    render(<Phone />);
    expect(swipe(navButton(), 2, 1)).toBe(true);
    expect(activeIndex()).toBe(1);
  });

  it("does nothing sideways with one tab, and still presses no button", () => {
    act(() => { strip().closeTab(tabAt(2).id); strip().closeTab(tabAt(0).id); });
    render(<Phone />);
    expect(swipe(navButton(), -80, 0)).toBe(false);
    expect(strip().tabs).toHaveLength(1);
  });

  it("does not fire Child's long-press when a slow swipe begins on it", () => {
    render(<Phone />);
    const child = screen.getByRole("button", { name: "actionChild" });
    fireEvent.pointerDown(child, { pointerId: 1, clientX: 200, clientY: 600 });
    fireEvent.touchStart(child, { touches: [finger(200, 600)], changedTouches: [finger(200, 600)] });
    fireEvent.pointerMove(child, { pointerId: 1, clientX: 150, clientY: 600 });
    fireEvent.touchMove(child, { touches: [finger(150, 600)], changedTouches: [finger(150, 600)] });
    act(() => { vi.advanceTimersByTime(LONG_PRESS_MS); });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    act(() => { fireEvent.touchEnd(child, { touches: [], changedTouches: [finger(120, 600)] }); });
    expect(activeIndex()).toBe(2);
  });

  it("is no swipe once a finger has been held still", () => {
    render(<Phone />);
    fireEvent.touchStart(navButton(), { touches: [finger(200, 600)], changedTouches: [finger(200, 600)] });
    act(() => { vi.advanceTimersByTime(LONG_PRESS_MS); });
    fireEvent.touchMove(navButton(), { touches: [finger(100, 600)], changedTouches: [finger(100, 600)] });
    fireEvent.touchEnd(navButton(), { touches: [], changedTouches: [finger(100, 600)] });
    expect(activeIndex()).toBe(1);
  });

  it("ignores a second finger", () => {
    render(<Phone />);
    fireEvent.touchStart(navButton(), { touches: [finger(200, 600)], changedTouches: [finger(200, 600)] });
    fireEvent.touchStart(navButton(), { touches: [finger(200, 600), finger(250, 600)], changedTouches: [finger(250, 600)] });
    fireEvent.touchEnd(navButton(), { touches: [], changedTouches: [finger(100, 600)] });
    expect(activeIndex()).toBe(1);
  });
});

describe("reordering the tab list by its handles", () => {
  const ROW = 60;
  beforeEach(() => {
    threeTabs();
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(ROW);
    render(<Phone />);
    openList();
  });
  afterEach(() => { vi.restoreAllMocks(); });

  const grip = (label: string) => within(sheet()).getByRole("button", { name: `tabsMove ${label}` });
  const order = () => strip().tabs.map((tab) => tab.customTitle ?? tab.title);
  const rows = () => within(sheet()).getAllByRole("listitem");
  const down = (label: string) => fireEvent.pointerDown(grip(label), { pointerId: 1, clientY: 300 });
  const moveBy = (dy: number) => { fireEvent.pointerMove(window, { pointerId: 1, clientY: 300 + dy }); };
  const drop = () => { fireEvent.pointerUp(window, { pointerId: 1 }); };
  const INITIAL = ["Today", "Weekend jobs", "Kitchen"];

  it("gives each row a handle, none with a single tab", () => {
    expect(within(sheet()).getAllByRole("button", { name: /^tabsMove/ })).toHaveLength(3);
    act(() => { strip().closeTab(tabAt(2).id); strip().closeTab(tabAt(0).id); });
    expect(within(sheet()).queryByRole("button", { name: /^tabsMove/ })).not.toBeInTheDocument();
  });

  it("lifts the row at once, makes room, and writes the order on the drop, the open tab still open", () => {
    const move = vi.spyOn(useTabsStore.getState(), "moveTab");
    down("Today");
    expect(rows()[0]?.className).toMatch(/rowLifted/);
    moveBy(2 * ROW);
    expect(rows()[0]?.style.transform).toBe(`translateY(${2 * ROW}px)`);
    expect(rows()[1]?.style.transform).toBe(`translateY(${-ROW}px)`);
    expect(order()).toEqual(INITIAL);
    const open = strip().activeTabId;
    drop();
    expect(order()).toEqual(["Weekend jobs", "Kitchen", "Today"]);
    expect(strip().activeTabId).toBe(open);
    expect(move).toHaveBeenCalledTimes(1);
    expect(rows()[0]?.style.transform).toBe("");
    expect(sheet()).toBeInTheDocument();
  });

  it("keeps the order across a restart", () => {
    down("Kitchen");
    moveBy(-2 * ROW);
    drop();
    reloadTabs();
    expect(order()).toEqual(["Kitchen", "Today", "Weekend jobs"]);
  });

  it("stays within the list", () => {
    down("Today");
    moveBy(-500);
    expect(rows()[0]?.style.transform).toBe("translateY(-12px)");
    moveBy(500);
    expect(rows()[0]?.style.transform).toBe(`translateY(${2 * ROW + 12}px)`);
  });

  it.each([
    ["a cancelled touch", () => { fireEvent.pointerCancel(window, { pointerId: 1 }); }],
    ["Android's back", () => { act(() => { dismissTopSheet(); }); }],
  ])("puts the row back after %s, leaving the list open", (_way, end) => {
    down("Today");
    moveBy(2 * ROW);
    end();
    drop();
    expect(order()).toEqual(INITIAL);
    expect(rows()[0]?.style.transform).toBe("");
    expect(sheet()).toBeInTheDocument();
  });

  it("saves a rename under way before it starts, and the renamed row has no handle", () => {
    holdRename("Today");
    expect(within(sheet()).queryByRole("button", { name: "tabsMove Today" })).not.toBeInTheDocument();
    fireEvent.change(within(sheet()).getByRole("textbox"), { target: { value: "Morning" } });
    down("Weekend jobs");
    expect(tabAt(0).customTitle).toBe("Morning");
    moveBy(-ROW);
    drop();
    expect(order()).toEqual(["Weekend jobs", "Morning", "Kitchen"]);
  });

  it("moves the tab it took when another closes mid-drag", () => {
    down("Kitchen");
    moveBy(-2 * ROW);
    act(() => { strip().closeTab(tabAt(0).id); });
    drop();
    expect(order()).toEqual(["Kitchen", "Weekend jobs"]);
  });

  it("writes nothing when the dragged tab itself closes mid-drag", () => {
    down("Kitchen");
    moveBy(-2 * ROW);
    act(() => { strip().closeTab(tabAt(2).id); });
    drop();
    expect(order()).toEqual(["Today", "Weekend jobs"]);
  });

  it("scrolls the list while the finger is at its edge, the row going with it", () => {
    const body = sheet().querySelector("[data-sheet-body]");
    const list = body?.querySelector("ul");
    if (!(body instanceof HTMLElement) || !list) throw new Error("no list");
    body.getBoundingClientRect = () => new DOMRect(0, 200, 390, 200);
    list.getBoundingClientRect = () => new DOMRect(0, 200 - body.scrollTop, 390, 180);
    down("Today");
    moveBy(80);
    act(() => { vi.advanceTimersByTime(3 * SCROLL_TICK_MS); });
    expect(body.scrollTop).toBe(30);
    expect(rows()[0]?.style.transform).toBe("translateY(110px)");
    drop();
    act(() => { vi.advanceTimersByTime(3 * SCROLL_TICK_MS); });
    expect(body.scrollTop).toBe(30);
  });

  it("moves the tab a place with the arrow keys, keeping the focus", () => {
    grip("Today").focus();
    fireEvent.keyDown(grip("Today"), { key: "ArrowDown" });
    expect(order()).toEqual(["Weekend jobs", "Today", "Kitchen"]);
    expect(grip("Today")).toHaveFocus();
    fireEvent.keyDown(grip("Today"), { key: "ArrowUp" });
    expect(order()).toEqual(INITIAL);
  });

  it("keeps a tab within its own group, by the handle and by the keys", () => {
    act(() => { strip().setPinned(tabAt(0).id, true); });
    down("Kitchen");
    moveBy(-500);
    expect(rows()[2]?.style.transform).toBe(`translateY(${-ROW - 12}px)`);
    drop();
    expect(order()).toEqual(["Today", "Kitchen", "Weekend jobs"]);

    down("Today");
    moveBy(2 * ROW);
    expect(rows()[0]?.style.transform).toBe("translateY(12px)");
    drop();
    fireEvent.keyDown(grip("Today"), { key: "ArrowDown" });
    fireEvent.keyDown(grip("Kitchen"), { key: "ArrowUp" });
    expect(order()).toEqual(["Today", "Kitchen", "Weekend jobs"]);
  });

  it("sets the order swipes follow", () => {
    down("Kitchen");
    moveBy(-2 * ROW);
    drop();
    act(() => { dismissTopSheet(); });
    const bar = document.querySelector("nav[data-tab-swipe] button");
    if (bar === null) throw new Error("no bar");
    swipe(bar, 100, 0);
    expect(tabAt(activeIndex()).customTitle).toBe("Today");
  });
});
