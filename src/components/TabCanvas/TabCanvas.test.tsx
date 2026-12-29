import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render } from "@testing-library/react";
import { useEffect } from "react";
import ActiveTab from "@/components/ActiveTab/ActiveTab";
import { useHotkeys } from "@/hooks/use-hotkeys";
import { useInputCapture, useIsInputCaptured } from "@/hooks/use-input-capture";
import { PHONE_LAYOUT_QUERY, TOUCH_ONLY_QUERY, TOUCH_QUERY } from "@/hooks/use-media-query";
import { usePublishSelection } from "@/hooks/use-publish-selection";
import { useTouchCommand } from "@/hooks/use-touch-command";
import { TabStoresContext } from "@/stores/tab-stores-context";
import { useBoardStore } from "@/stores/use-board-store";
import { useCommandSurfaceStore, allSurfaceCommands } from "@/stores/use-command-surface-store";
import { useFullscreenStore } from "@/stores/use-fullscreen-store";
import { useInputCaptureStore } from "@/stores/use-input-capture-store";
import { useMindmapStore } from "@/stores/use-mindmap-store";
import { useSelectionSurfaceStore } from "@/stores/use-selection-surface-store";
import { reloadTabs, useTabsStore } from "@/stores/use-tabs-store";
import type { Binding } from "@/utils/hotkeys/chord";
import { findAnchorElement } from "@/utils/anchor-element";
import { TAB_PREPARE_MS, TAB_SLIDE_MS } from "@/utils/touch/gestures";

const probe = vi.hoisted(() => ({ mounts: [] as string[], renders: [] as string[], keys: [] as string[] }));

const BINDINGS: readonly Binding<string>[] = [{
  id: "probe.key",
  chord: { code: "KeyJ" },
  labelKey: "createChild",
  section: "mindmap",
  run: (title) => probe.keys.push(title),
}];

/** A view that does what the real ones do while mounted: keys, commands, selection, capture. */
function ProbeView({ kind }: { kind: string }) {
  const title = useMindmapStore((s) => s.subtreeRootId ?? "root");
  const captured = useIsInputCaptured();
  useHotkeys(BINDINGS, title, !captured);
  useTouchCommand({ id: `probe.${title}`, labelKey: "commandNewTask", canRun: () => true, run: () => undefined });
  probe.renders.push(title);
  usePublishSelection([title === "root" ? "goal" : "task"]);
  useInputCapture(title === "Kitchen");
  useEffect(() => { probe.mounts.push(title); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  return <div data-testid={`view-${title}`} data-row-id="same">{kind}</div>;
}

vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string) => key }) }));
vi.mock("@/components/FilterChips/FilterChips", () => ({ default: () => null }));
vi.mock("@/components/TopBar/TopBar", () => ({ default: () => null }));
vi.mock("@/components/TopBar/AgentStatus", () => ({ default: () => null }));
vi.mock("@/components/MindmapView/MindmapView", () => ({ default: () => <ProbeView kind="mindmap" /> }));
vi.mock("@/components/ListView/ListView", () => ({ default: () => <ProbeView kind="list" /> }));
vi.mock("@/components/ZenView/ZenView", () => ({ default: () => <ProbeView kind="zen" /> }));
vi.mock("@/hooks/use-global-hotkeys", () => ({ useGlobalHotkeys: () => undefined }));
vi.mock("@/hooks/use-two-finger-preset", () => ({ useTwoFingerPreset: () => undefined }));
vi.mock("@/api/window", () => ({ closeWindow: vi.fn(), openBoardWindow: vi.fn(), focusBoardWindow: vi.fn() }));
vi.mock("@/api/board", () => ({ sendTabToWindow: vi.fn() }));

/** A phone's screen width, so the canvas has a pitch to move by. */
const WIDTH = 400;

let media: string[] = [];
const PHONE = [TOUCH_QUERY, TOUCH_ONLY_QUERY, PHONE_LAYOUT_QUERY];

function Root() {
  const stores = useTabsStore((s) => s.tabs.find((tab) => tab.id === s.activeTabId)?.stores);
  if (stores === undefined) return null;
  return <TabStoresContext.Provider value={stores}><ActiveTab /></TabStoresContext.Provider>;
}

const tabs = () => useTabsStore.getState().tabs;
const activeIndex = () => tabs().findIndex((tab) => tab.id === useTabsStore.getState().activeTabId);

/** Four tabs, each rooted somewhere of its own; the second is open. */
function fourTabs(): void {
  const { openTab } = useTabsStore.getState();
  openTab();
  openTab();
  openTab();
  ["Today", "Garden", "Kitchen", "Shed"].forEach((title, index) => {
    tabs()[index]?.stores.mindmap.setState({ subtreeRootId: title, subtreeNav: { currentTitle: title, ancestors: [] } });
    tabs()[index]?.stores.view.getState().setView(index % 2 === 0 ? "zen" : "list");
  });
  useTabsStore.getState().activateAt(1);
}

/** Lets the idle preparation run: one neighbour at a time. */
function idle(): void {
  act(() => { vi.advanceTimersByTime(TAB_PREPARE_MS); });
  act(() => { vi.advanceTimersByTime(TAB_PREPARE_MS); });
}

function element(selector: string): HTMLElement {
  const found = document.querySelector<HTMLElement>(selector);
  if (found === null) throw new Error(`nothing matches ${selector}`);
  return found;
}

const canvas = () => element("[data-tab-strip]");
const panels = () => [...document.querySelectorAll<HTMLElement>("[data-tab-offset]")];
const panelAt = (offset: number) => element(`[data-tab-offset="${offset}"]`);
const bar = () => element("nav[data-tab-swipe] button");
const at = (dx: number) => ({ touches: [{ clientX: 200 + dx, clientY: 600 }], changedTouches: [{ clientX: 200 + dx, clientY: 600 }] });
const lift = (dx: number) => ({ touches: [], changedTouches: [{ clientX: 200 + dx, clientY: 600 }] });
const drag = (dx: number) => act(() => {
  fireEvent.touchStart(bar(), at(0));
  fireEvent.touchMove(bar(), at(dx));
});
const release = (dx: number) => act(() => { fireEvent.touchEnd(bar(), lift(dx)); });
const swipe = (dx: number) => { drag(dx); release(dx); };
const settled = () => act(() => { vi.advanceTimersByTime(TAB_SLIDE_MS); });

beforeEach(() => {
  vi.useFakeTimers();
  media = PHONE;
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: media.includes(query),
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  }));
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(WIDTH);
  probe.mounts.length = 0;
  probe.renders.length = 0;
  probe.keys.length = 0;
  localStorage.clear();
  reloadTabs();
  fourTabs();
  useBoardStore.setState({ isLoading: false });
  useFullscreenStore.setState({ isFullscreen: false });
  useCommandSurfaceStore.setState({ tables: new Map(), revision: 0 });
  useSelectionSurfaceStore.setState({ kinds: [] });
  useInputCaptureStore.setState({ captors: new Set() });
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe("the phone's tab canvas", () => {
  it("mounts the open tab first, then its two neighbours once idle, and never more", () => {
    render(<Root />);
    expect(panels()).toHaveLength(1);
    idle();
    expect(panels()).toHaveLength(3);
    expect(panelAt(-1)).toHaveTextContent("zen");
    expect(panelAt(-1).querySelector("[data-testid=view-Today]")).not.toBeNull();
    expect(panelAt(1).querySelector("[data-testid=view-Kitchen]")).not.toBeNull();
    expect(document.querySelector("[data-testid=view-Shed]")).toBeNull();
  });

  it("mounts the neighbours at once when a swipe begins before they are ready", () => {
    render(<Root />);
    drag(-80);
    expect(panelAt(1).querySelector("[data-testid=view-Kitchen]")).not.toBeNull();
    expect(panelAt(-1).querySelector("[data-testid=view-Today]")).not.toBeNull();
  });

  it("follows the finger, and on release settles on the neighbour without mounting it again", () => {
    render(<Root />);
    idle();
    const neighbour = element("[data-testid=view-Kitchen]");
    drag(-80);
    expect(canvas().style.transform).toBe("translateX(-80px)");
    expect(canvas()).toHaveAttribute("data-moving");
    release(-80);
    expect(activeIndex()).toBe(2);
    expect(panelAt(0)).toContainElement(neighbour);
    expect(element("[data-testid=view-Kitchen]")).toBe(neighbour);
    expect(probe.mounts.filter((title) => title === "Kitchen")).toHaveLength(1);
    // It runs to rest from where it was drawn, and leaves no transform behind.
    expect(canvas().style.transition).toContain("transform");
    settled();
    expect(canvas().getAttribute("style") ?? "").toBe("");
    expect(canvas()).not.toHaveAttribute("data-moving");
  });

  it("renders neither view to hand the screen from one tab to the other", () => {
    render(<Root />);
    idle();
    probe.renders.length = 0;
    // Back to Today: neither it nor Garden asks for the keyboard.
    swipe(80);
    settled();
    expect(probe.renders.filter((title) => title === "Garden" || title === "Today")).toEqual([]);
  });

  it("keeps the tab just left mounted, on the other side", () => {
    render(<Root />);
    idle();
    const left = element("[data-testid=view-Garden]");
    swipe(-80);
    expect(panelAt(-1)).toContainElement(left);
    idle();
    expect(panelAt(1).querySelector("[data-testid=view-Shed]")).not.toBeNull();
    expect(panels()).toHaveLength(3);
  });

  it("goes back to the previous tab rightwards", () => {
    render(<Root />);
    idle();
    drag(80);
    expect(canvas().style.transform).toBe("translateX(80px)");
    release(80);
    expect(activeIndex()).toBe(0);
    expect(panelAt(0).querySelector("[data-testid=view-Today]")).not.toBeNull();
  });

  it("springs back from a swipe too short", () => {
    render(<Root />);
    idle();
    drag(-30);
    release(-30);
    expect(activeIndex()).toBe(1);
    expect(canvas().style.transform).toBe("");
    settled();
    expect(canvas()).not.toHaveAttribute("data-moving");
  });

  it("pulls only a little past the last and first tab", () => {
    render(<Root />);
    act(() => useTabsStore.getState().activateAt(0));
    drag(100);
    expect(canvas().style.transform).toBe("translateX(25px)");
    release(100);
    expect(activeIndex()).toBe(0);
    settled();
    act(() => useTabsStore.getState().activateAt(3));
    drag(-400);
    expect(canvas().style.transform).toBe("translateX(-48px)");
  });

  it("takes a second swipe while the first is still settling, and lands two along", () => {
    render(<Root />);
    idle();
    swipe(-80);
    swipe(-80);
    expect(activeIndex()).toBe(3);
    settled();
    expect(canvas().getAttribute("style") ?? "").toBe("");
  });

  it("moves nothing and mounts no neighbour with reduced motion", () => {
    media = [...PHONE, "(prefers-reduced-motion: reduce)"];
    render(<Root />);
    idle();
    drag(-80);
    expect(panels()).toHaveLength(1);
    expect(canvas().style.transform).toBe("");
    release(-80);
    expect(activeIndex()).toBe(2);
    expect(panels()).toHaveLength(1);
  });

  it("mounts one view and no canvas on the desktop", () => {
    media = [];
    render(<Root />);
    idle();
    expect(probe.mounts).toEqual(["Garden"]);
    expect(document.querySelector("[data-tab-strip]")).toBeNull();
  });
});

describe("a panel beside the view in use", () => {
  beforeEach(() => {
    render(<Root />);
    idle();
  });

  it("is inert and hidden from assistive technology", () => {
    expect(panelAt(1)).toHaveAttribute("inert");
    expect(panelAt(1)).toHaveAttribute("aria-hidden", "true");
    expect(panelAt(0)).not.toHaveAttribute("inert");
    expect(panelAt(0)).not.toHaveAttribute("aria-hidden");
  });

  it("takes no keys and publishes no command, selection or capture", () => {
    fireEvent.keyDown(window, { code: "KeyJ" });
    expect(probe.keys).toEqual(["Garden"]);
    const ids = allSurfaceCommands(useCommandSurfaceStore.getState().tables).map((command) => command.id);
    expect(ids.filter((id) => id.startsWith("probe."))).toEqual(["probe.key", "probe.Garden"]);
    expect(useSelectionSurfaceStore.getState().kinds).toEqual(["task"]);
    // The third tab's view asks for the keyboard; beside the open one it does not get it.
    expect(useInputCaptureStore.getState().captors.size).toBe(0);
  });

  it("hands all of it over when it comes into use", () => {
    swipe(-80);
    fireEvent.keyDown(window, { code: "KeyJ" });
    expect(probe.keys).toEqual([]);
    expect(useInputCaptureStore.getState().captors.size).toBe(1);
    const ids = allSurfaceCommands(useCommandSurfaceStore.getState().tables).map((command) => command.id);
    expect(ids.filter((id) => id.startsWith("probe."))).toEqual(["probe.key", "probe.Kitchen"]);
  });

  it("is passed over when the page is searched for a node", () => {
    expect(findAnchorElement("data-row-id", "same")).toBe(panelAt(0).querySelector("[data-row-id]"));
  });
});
