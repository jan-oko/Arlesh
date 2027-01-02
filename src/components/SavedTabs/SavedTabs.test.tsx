import { describe, it, expect, vi, beforeEach } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import "@/i18n";
import type { MindmapLoad } from "@/api/mindmap";
import type { CreateSavedTabRequest, SavedTab, UpdateSavedTabRequest } from "@/api/saved-tabs";
import App from "@/App";
import { useBoardStore } from "@/stores/use-board-store";
import { useSavedTabsStore } from "@/stores/use-saved-tabs-store";
import { useSavedTabsUiStore } from "@/stores/use-saved-tabs-ui-store";
import { reloadTabs, useTabsStore } from "@/stores/use-tabs-store";
import { writeSetup } from "@/utils/saved-tab-setup";
import { DEFAULT_TAB_STATE } from "@/stores/tab-stores";
import { currentScopeKey } from "@/utils/current-scope";

const api = vi.hoisted(() => ({
  createSavedTab: vi.fn(), updateSavedTab: vi.fn(), deleteSavedTab: vi.fn(), moveSavedTab: vi.fn(),
}));
vi.mock("@/api/saved-tabs", () => api);
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve(null)) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})), emitTo: vi.fn() }));
vi.mock("@/components/ActiveTab/ActiveTab", () => ({ default: () => null }));

const SETUP = writeSetup(null, DEFAULT_TAB_STATE, null);

function saved(id: string, name: string, position: number, extra: Partial<SavedTab> = {}): SavedTab {
  return { id, name, position, place: null, setup: SETUP, created_at: "2027-01-02T12:00:00", ...extra };
}

const ROWS = [saved("1", "Bugs", 1), saved("2", "לימודים", 2), saved("3", "Bugs", 3)];

function board(rows: SavedTab[]): MindmapLoad {
  return {
    domains: [], goals: [], tasks: [], commitments: [], expectations: [], infos: [], flows: [], flow_goals: [],
    flow_tasks: [], flow_commitments: [], flow_expectations: [], flow_cycles: [], flow_dependencies: [],
    block_reasons: [], task_dependencies: [], flow_instance_nodes: [], lifecycles: [], habits: [], saved_tabs: rows,
  };
}

const hear = (rows: SavedTab[]) => act(() => useSavedTabsStore.getState().receive(board(rows)));
const activeTab = () => {
  const { tabs, activeTabId } = useTabsStore.getState();
  const tab = tabs.find((candidate) => candidate.id === activeTabId);
  if (tab === undefined) throw new Error("no active tab");
  return tab;
};

const chord = (code: string) => fireEvent.keyDown(document.activeElement ?? document.body, { code, ctrlKey: true });
const openMenu = () => fireEvent.click(screen.getByRole("button", { name: "Saved tabs" }));
const search = () => screen.getByRole("textbox", { name: "Search saved tabs" });
const names = () => screen.getAllByRole("listitem").map((item) => item.querySelector("[dir='auto']")?.textContent);
const highlighted = () => document.querySelector("[aria-current='true']");

beforeEach(() => {
  vi.clearAllMocks();
  localStorage.clear();
  reloadTabs();
  useSavedTabsStore.setState({ rows: null, load: null, writes: [] });
  useSavedTabsUiStore.setState({ surface: null, notice: null, goneId: null });
  useBoardStore.setState({
    settle: () => {
      useSavedTabsStore.getState().receive(board([...(useSavedTabsStore.getState().rows ?? [])]));
      return Promise.resolve();
    },
  });
  api.createSavedTab.mockImplementation((request: CreateSavedTabRequest) =>
    Promise.resolve(saved(request.id, request.name, 9, { place: request.place, setup: request.setup })));
  api.updateSavedTab.mockImplementation((id: string, request: UpdateSavedTabRequest) =>
    Promise.resolve(saved(id, request.name, 1, { place: request.place, setup: request.setup })));
  api.deleteSavedTab.mockResolvedValue(undefined);
});

describe("the save field", () => {
  it("opens on Ctrl+D with the tab's label, saves on Enter and offers no scope without one", async () => {
    render(<App />);
    hear([]);
    chord("KeyD");
    const field = screen.getByRole("textbox", { name: "Name" });
    expect(field).toHaveValue("All");
    expect(field).toHaveFocus();
    expect(screen.queryByRole("radio")).toBeNull();
    fireEvent.change(field, { target: { value: "Everything" } });
    await act(async () => { fireEvent.submit(field.closest("form") ?? field); });
    expect(api.createSavedTab).toHaveBeenCalledWith(expect.objectContaining({ name: "Everything" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByText("Saved “Everything”")).toBeInTheDocument();
    expect(activeTab().saved).not.toBeNull();
  });

  it("offers the current week or this one, and Escape saves nothing", () => {
    render(<App />);
    hear([]);
    act(() => activeTab().stores.filter.getState().setPlanScope(currentScopeKey("week", new Date())));
    chord("KeyD");
    expect(screen.getByRole("radio", { name: "Always the current week" })).toBeChecked();
    expect(screen.getByRole("radio", { name: /^Only / })).not.toBeChecked();
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Name" }), { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(api.createSavedTab).not.toHaveBeenCalled();
  });

  it("is not opened by Ctrl+D on a linked tab: that updates, or says it is up to date", async () => {
    render(<App />);
    hear([]);
    chord("KeyD");
    await act(async () => { fireEvent.submit(screen.getByRole("textbox", { name: "Name" }).closest("form") as Element); });
    await act(async () => { chord("KeyD"); });
    expect(screen.getByText("“All” is up to date")).toBeInTheDocument();
    expect(screen.queryByRole("img", { name: "Changed from saved" })).toBeNull();

    act(() => activeTab().stores.view.getState().setView("list"));
    expect(screen.getByRole("img", { name: "Changed from saved" })).toHaveAttribute("title", "Changed from “All”");
    await act(async () => { chord("KeyD"); });
    expect(api.updateSavedTab).toHaveBeenCalledOnce();
    expect(screen.getByText("Updated “All”")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Undo" })).toBeInTheDocument();
    expect(screen.queryByRole("img", { name: "Changed from saved" })).toBeNull();
  });
});

describe("the menu", () => {
  it("opens on Ctrl+B and closes on a second one, Escape or a press outside", () => {
    render(<App />);
    hear([]);
    chord("KeyB");
    expect(search()).toHaveFocus();
    expect(screen.getByText("Nothing saved yet.")).toBeInTheDocument();
    chord("KeyB");
    expect(screen.queryByRole("dialog")).toBeNull();
    openMenu();
    fireEvent.keyDown(search(), { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    openMenu();
    fireEvent.mouseDown(document.body);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("says the list is loading before the first board", () => {
    render(<App />);
    openMenu();
    expect(screen.getByText("Loading…")).toBeInTheDocument();
  });

  it("gives the focus back to what had it", () => {
    render(<App />);
    hear([]);
    const button = screen.getByRole("button", { name: "New tab" });
    button.focus();
    chord("KeyB");
    fireEvent.keyDown(search(), { key: "Escape" });
    expect(button).toHaveFocus();
  });

  it("highlights the first row, which only the keyboard moves; a click opens the one clicked", () => {
    render(<App />);
    hear(ROWS);
    openMenu();
    expect(names()).toEqual(["Bugs", "לימודים", "Bugs"]);
    const buttons = () => screen.getAllByRole("button", { name: /^(Bugs|לימודים)/ });
    expect(highlighted()).toBe(buttons()[0]);
    fireEvent.mouseEnter(buttons()[1] as Element);
    expect(highlighted()).toBe(buttons()[0]);
    fireEvent.keyDown(search(), { key: "ArrowDown" });
    expect(highlighted()).toBe(buttons()[1]);
    fireEvent.click(buttons()[2] as Element);
    expect(activeTab().saved?.id).toBe("3");
  });

  it("searches names and what a row opens on, and Enter opens the first hit", () => {
    render(<App />);
    hear([...ROWS, saved("4", "Board", 4, { setup: writeSetup(null, { ...DEFAULT_TAB_STATE, view: { ...DEFAULT_TAB_STATE.view, view: "zen" } }, null) })]);
    openMenu();
    fireEvent.change(search(), { target: { value: "zen" } });
    expect(names()).toEqual(["Board"]);
    fireEvent.change(search(), { target: { value: "nothing like it" } });
    expect(screen.getByText("No saved tab matches.")).toBeInTheDocument();
    fireEvent.change(search(), { target: { value: "לימוד" } });
    fireEvent.keyDown(search(), { key: "Enter" });
    expect(activeTab().saved?.id).toBe("2");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("puts the open tab's actions first, with Update greyed until there is something to save", async () => {
    render(<App />);
    hear(ROWS);
    openMenu();
    expect(screen.getByRole("button", { name: "Save this tab" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /^לימודים/ }));
    openMenu();
    expect(screen.getByText("This tab: לימודים")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Update" })).toBeDisabled();
    expect(screen.queryByRole("button", { name: "Back to saved" })).toBeNull();
    act(() => activeTab().stores.view.getState().setView("list"));
    expect(screen.getByText("This tab: לימודים, changed")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Update" })).toBeEnabled();
    fireEvent.click(screen.getByRole("button", { name: "Back to saved" }));
    expect(activeTab().stores.view.getState().view).toBe("mindmap");
  });

  it("offers a second tab, a rename and a removal on a row", async () => {
    render(<App />);
    hear(ROWS);
    openMenu();
    const more = () => screen.getAllByRole("button", { name: "More for Bugs" })[0] as Element;
    fireEvent.click(more());
    fireEvent.click(screen.getByRole("button", { name: "Rename" }));
    const field = screen.getByRole("textbox", { name: "Name" });
    fireEvent.change(field, { target: { value: "Defects" } });
    await act(async () => { fireEvent.submit(field.closest("form") as Element); });
    expect(names()?.[0]).toBe("Defects");
    fireEvent.click(screen.getByRole("button", { name: "More for Defects" }));
    await act(async () => { fireEvent.click(screen.getByRole("button", { name: "Remove" })); });
    expect(api.deleteSavedTab).toHaveBeenCalledWith("1");
    expect(screen.getByText("Removed “Defects” from saved")).toBeInTheDocument();
    expect(names()).toEqual(["לימודים", "Bugs"]);
  });

  it("greys a row whose place was deleted, and asks before removing it", async () => {
    render(<App />);
    hear([saved("1", "Kitchen", 1, { place: { kind: "task", id: "gone" } })]);
    openMenu();
    expect(screen.getByText("Its place was deleted")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /^Kitchen/ }));
    expect(screen.getByRole("dialog", { name: "“Kitchen” can’t open: its place was deleted." })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Keep it" })).toBeInTheDocument();
    await act(async () => { fireEvent.click(screen.getByRole("button", { name: "Remove from saved" })); });
    expect(api.deleteSavedTab).toHaveBeenCalledWith("1");
  });
});

describe("the order", () => {
  const ABC = [saved("1", "Alpha", 1), saved("2", "Beta", 2), saved("3", "Gamma", 3)];
  const grip = (name: string) => screen.getByRole("button", { name: `Move ${name}` });

  beforeEach(() => {
    api.moveSavedTab.mockResolvedValue(undefined);
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(40);
  });

  it("moves a row with the arrows on its grip, and shows the order only once the server has it", async () => {
    render(<App />);
    hear(ABC);
    openMenu();
    let answer: () => void = () => {};
    api.moveSavedTab.mockReturnValue(new Promise<void>((resolve) => { answer = resolve; }));
    fireEvent.keyDown(grip("Alpha"), { key: "ArrowDown" });
    expect(api.moveSavedTab).toHaveBeenCalledWith("1", { after: "2", before: "3" });
    expect(names()).toEqual(["Alpha", "Beta", "Gamma"]);
    expect(screen.getByText("Saving…")).toBeInTheDocument();
    await act(async () => { answer(); });
    hear([saved("2", "Beta", 1), saved("1", "Alpha", 2), saved("3", "Gamma", 3)]);
    expect(names()).toEqual(["Beta", "Alpha", "Gamma"]);
  });

  it("does nothing past either end, and offers no grip while searching", () => {
    render(<App />);
    hear(ABC);
    openMenu();
    fireEvent.keyDown(grip("Alpha"), { key: "ArrowUp" });
    fireEvent.keyDown(grip("Gamma"), { key: "ArrowDown" });
    expect(api.moveSavedTab).not.toHaveBeenCalled();
    fireEvent.change(search(), { target: { value: "a" } });
    expect(screen.queryByRole("button", { name: "Move Alpha" })).toBeNull();
  });

  it("writes a drag once, on the drop, following the row if another device moved it mid-drag", async () => {
    render(<App />);
    hear(ABC);
    openMenu();
    fireEvent.pointerDown(grip("Gamma"), { pointerId: 1, button: 0, clientY: 100 });
    fireEvent.pointerMove(window, { pointerId: 1, clientY: 20 });
    expect(api.moveSavedTab).not.toHaveBeenCalled();
    hear([saved("3", "Gamma", 0), saved("1", "Alpha", 1), saved("2", "Beta", 2), saved("4", "Delta", 3)]);
    await act(async () => { fireEvent.pointerUp(window, { pointerId: 1, clientY: 20 }); });
    expect(api.moveSavedTab).not.toHaveBeenCalled();

    fireEvent.pointerDown(grip("Gamma"), { pointerId: 2, button: 0, clientY: 100 });
    fireEvent.pointerMove(window, { pointerId: 2, clientY: 180 });
    await act(async () => { fireEvent.pointerUp(window, { pointerId: 2, clientY: 180 }); });
    expect(api.moveSavedTab).toHaveBeenCalledExactlyOnceWith("3", { after: "2", before: "4" });
  });
});

describe("the tab's menu", () => {
  it("saves, and on a linked tab offers Update and Save as new", async () => {
    render(<App />);
    hear([]);
    const tab = () => screen.getAllByRole("tab")[0] as Element;
    fireEvent.contextMenu(tab());
    fireEvent.click(screen.getByRole("menuitem", { name: "Save tab…" }));
    await act(async () => { fireEvent.submit(screen.getByRole("textbox", { name: "Name" }).closest("form") as Element); });
    expect(tab()).toHaveAttribute("title", "All · saved as “All”");
    fireEvent.contextMenu(tab());
    expect(screen.getByRole("menuitem", { name: "Update saved tab" })).toBeDisabled();
    expect(screen.getByRole("menuitem", { name: "Save as new…" })).toBeInTheDocument();
    expect(screen.queryByRole("menuitem", { name: "Back to saved" })).toBeNull();
  });
});
