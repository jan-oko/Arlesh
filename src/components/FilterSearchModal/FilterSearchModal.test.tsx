import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, renderHook, screen, fireEvent, within } from "@testing-library/react";
import FilterSearchModal from "./FilterSearchModal";
import { useFilterStore } from "@/stores/use-filter-store";
import { useListFilterStore } from "@/stores/use-list-filter-store";
import { useViewStore } from "@/stores/use-view-store";
import { useFilterDisplay } from "@/hooks/use-filter-display";
import { useGlobalHotkeys } from "@/hooks/use-global-hotkeys";
import { useMindmapStore } from "@/stores/use-mindmap-store";
import { dismissTopSheet } from "@/utils/dismiss-sheet";
import { storedRowId } from "@/test/stored-id";
import { ALL_FILTER, ALL_LIST_FILTER } from "@/test/all-filter";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key, i18n: { dir: () => "ltr" } }),
}));

vi.mock("@/hooks/use-filter-display");
vi.mock("@/hooks/use-close-to-tray", () => ({ useQuit: () => vi.fn() }));

const mockUseFilterDisplay = vi.mocked(useFilterDisplay);

const DISPLAY = {
  tagOptions: [{ id: storedRowId(1), label: "urgent", color: "#e74c3c" }, { id: storedRowId(2), label: "home", color: null }],
  tagName: (id: string) => (id === storedRowId(1) ? "urgent" : "home"), tagColor: () => null,
  nodeLabel: (ref: string) => ref, nodeColor: () => null,
  antecedentPool: [
    { id: "aspect-1", label: "ARLESH", color: null, path: "" },
    { id: `domain-${storedRowId(2)}`, label: "Connections", color: null, path: "Growth › BOND" },
    { id: "project-1", label: "Rocket", color: null, path: "" },
  ],
  dependencyPool: [
    { id: `task-${storedRowId(9)}`, label: "Fuel up", color: null, path: "" },
    { id: `task-${storedRowId(10)}`, label: "Connections review", color: null, path: "Growth" },
  ],
  displayTaskStatus: (v: string) => v, displayGoalStatus: (v: string) => `goal ${v}`,
  displayProjectStatus: (v: string) => `project ${v}`, displayVerdict: (v: string) => v,
  displayScopeState: (v: string) => v, displayBlocked: (v: string) => v,
  displayAgentic: (v: string) => v,
  displayAsynchronous: (v: string) => v,
};

beforeEach(() => {
  useFilterStore.setState({ filter: { ...ALL_FILTER }, searchOpen: false, popoverOpen: false });
  useListFilterStore.setState({ filter: { ...ALL_LIST_FILTER, pills: { ...ALL_LIST_FILTER.pills } } });
  useViewStore.setState({ view: "list" });
  mockUseFilterDisplay.mockReturnValue(DISPLAY);
});

const box = () => screen.getByRole("combobox", { name: "search.dialogLabel" });
const option = (name: string) => screen.getByRole("option", { name });
const optionLabels = () => screen.getAllByRole("option").map((o) => o.querySelector("[class*=title]")?.textContent);
const switchOption = (label: string, state: string) => {
  const found = screen.getByRole("option", { name: new RegExp(`^${label}`) });
  expect(within(found).getByText(state)).toBeInTheDocument();
  return found;
};
const headings = () => screen.getAllByRole("group").map((g) => g.getAttribute("aria-label"));

describe("FilterSearchModal", () => {

  describe("ways out (the phone has no Escape key)", () => {
    it("closes on the close button", () => {
      const onClose = vi.fn();
      render(<FilterSearchModal onClose={onClose} />);
      fireEvent.click(screen.getByRole("button", { name: "sheetClose" }));
      expect(onClose).toHaveBeenCalledTimes(1);
    });

    it("closes on a tap outside the panel, and not on a tap inside it", () => {
      const onClose = vi.fn();
      const { container } = render(<FilterSearchModal onClose={onClose} />);
      fireEvent.click(screen.getByRole("dialog"));
      expect(onClose).not.toHaveBeenCalled();
      const overlay = container.firstElementChild;
      if (overlay === null) throw new Error("no overlay");
      fireEvent.click(overlay);
      expect(onClose).toHaveBeenCalledTimes(1);
    });

    it("closes once on Android's back, which Escapes the top dialog", () => {
      const onClose = vi.fn();
      render(<FilterSearchModal onClose={onClose} />);
      expect(dismissTopSheet()).toBe(true);
      expect(onClose).toHaveBeenCalledTimes(1);
    });
  });
  it("opens with the search focused", () => {
    render(<FilterSearchModal onClose={vi.fn()} />);
    expect(box()).toHaveFocus();
  });

  it("shows only the search box until something is typed", () => {
    render(<FilterSearchModal onClose={vi.fn()} />);
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    expect(screen.queryByRole("option")).not.toBeInTheDocument();
  });

  it("finds nodes by name in the List View, as Under and Depends on results, with their path", () => {
    render(<FilterSearchModal onClose={vi.fn()} />);
    fireEvent.change(box(), { target: { value: "connections" } });
    expect(headings()).toEqual(["groups.antecedent", "groups.dependency"]);
    const under = screen.getByRole("group", { name: "groups.antecedent" });
    expect(within(under).getByText("search.nodePrefix")).toBeInTheDocument();
    expect(within(under).getByText("(Growth › BOND)")).toBeInTheDocument();
    fireEvent.change(box(), { target: { value: "ARLESH" } });
    expect(optionLabels()).toEqual(["ARLESH"]);
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(useListFilterStore.getState().filter.pills.antecedent).toEqual([{ value: "aspect-1", mode: "all" }]);
  });

  it("lists Under and Depends on after every other group, the switches included", () => {
    render(<FilterSearchModal onClose={vi.fn()} />);
    fireEvent.change(box(), { target: { value: "e" } });
    const order = headings();
    expect(order.slice(-3)).toEqual(["groups.switches", "groups.antecedent", "groups.dependency"]);
    expect(order[0]).toBe("groups.tag");
  });

  it("adds Depends on from a node result", () => {
    render(<FilterSearchModal onClose={vi.fn()} />);
    fireEvent.change(box(), { target: { value: "connections" } });
    fireEvent.click(within(screen.getByRole("group", { name: "groups.dependency" })).getByRole("option"), { shiftKey: true });
    expect(useListFilterStore.getState().filter.pills.dependency).toEqual([{ value: `task-${storedRowId(10)}`, mode: "any" }]);
  });

  it("outside the List View, says node filters are List View only instead of showing nothing", () => {
    useViewStore.setState({ view: "mindmap" });
    render(<FilterSearchModal onClose={vi.fn()} />);
    fireEvent.change(box(), { target: { value: "ARLESH" } });
    expect(screen.queryByRole("option")).not.toBeInTheDocument();
    expect(screen.getByText("search.nodesListOnly")).toBeInTheDocument();
    expect(screen.queryByText("search.noResults")).not.toBeInTheDocument();
  });

  it("offers only Tags and the switches outside the List View", () => {
    useViewStore.setState({ view: "mindmap" });
    render(<FilterSearchModal onClose={vi.fn()} />);
    fireEvent.change(box(), { target: { value: "e" } });
    expect(headings()).toEqual(["groups.tag", "groups.switches"]);
  });

  it("says when nothing matches", () => {
    render(<FilterSearchModal onClose={vi.fn()} />);
    fireEvent.change(box(), { target: { value: "zzz" } });
    expect(screen.getByText("search.noResults")).toBeInTheDocument();
  });

  it("narrows by value and by a dimension's name, old names included", () => {
    render(<FilterSearchModal onClose={vi.fn()} />);
    fireEvent.change(box(), { target: { value: "rock" } });
    expect(optionLabels()).toEqual(["Rocket"]);
    fireEvent.change(box(), { target: { value: "dependency" } });
    expect(optionLabels()).toContain("Fuel up");
  });

  it.each([
    { keys: {}, mode: "all" },
    { keys: { shiftKey: true }, mode: "any" },
    { keys: { altKey: true }, mode: "exclude" },
  ])("Enter with $keys adds the highlighted value as $mode, clears the query and stays open", ({ keys, mode }) => {
    const onClose = vi.fn();
    render(<FilterSearchModal onClose={onClose} />);
    fireEvent.change(box(), { target: { value: "urg" } });
    fireEvent.keyDown(box(), { key: "Enter", ...keys });
    expect(useFilterStore.getState().filter.tagFilters).toEqual([{ tagId: storedRowId(1), mode }]);
    expect(box()).toHaveValue("");
    expect(onClose).not.toHaveBeenCalled();
    expect(screen.queryByRole("option", { name: "urgent" })).not.toBeInTheDocument();
  });

  it("adds with a click, reading its modifiers", () => {
    render(<FilterSearchModal onClose={vi.fn()} />);
    fireEvent.change(box(), { target: { value: "done" } });
    fireEvent.click(option("done"), { altKey: true });
    expect(useListFilterStore.getState().filter.pills.taskStatus).toEqual([{ value: "done", mode: "exclude" }]);
  });

  it("walks the results with the arrows", () => {
    render(<FilterSearchModal onClose={vi.fn()} />);
    fireEvent.change(box(), { target: { value: "o" } });
    fireEvent.keyDown(box(), { key: "ArrowDown" });
    expect(screen.getAllByRole("option")[1]).toHaveAttribute("aria-selected", "true");
    fireEvent.keyDown(box(), { key: "ArrowUp" });
    expect(screen.getAllByRole("option")[0]).toHaveAttribute("aria-selected", "true");
  });

  it("offers each yes/no dimension once, found by its Not wording too, and adds Not with Alt", () => {
    render(<FilterSearchModal onClose={vi.fn()} />);
    fireEvent.change(box(), { target: { value: "not_blocked" } });
    expect(optionLabels()).toEqual(["blocked"]);
    fireEvent.keyDown(box(), { key: "Enter", altKey: true });
    expect(useListFilterStore.getState().filter.pills.blocked).toEqual([{ value: "blocked", mode: "exclude" }]);
  });

  it("adds a yes/no pill with Shift as Any", () => {
    render(<FilterSearchModal onClose={vi.fn()} />);
    fireEvent.change(box(), { target: { value: "agentic" } });
    fireEvent.click(option("agentic"), { shiftKey: true });
    expect(useListFilterStore.getState().filter.pills.agentic).toEqual([{ value: "agentic", mode: "any" }]);
  });

  describe("switches", () => {
    it("includes Archived on Enter, excludes it on Alt+Enter, and clears it when picked in its own state", () => {
      render(<FilterSearchModal onClose={vi.fn()} />);
      fireEvent.change(box(), { target: { value: "archivedPill" } });
      fireEvent.keyDown(box(), { key: "Enter" });
      expect(useFilterStore.getState().filter.archivedMode).toBe("include");
      fireEvent.change(box(), { target: { value: "archivedPill" } });
      switchOption("archivedPill", "search.switchState.include");
      fireEvent.keyDown(box(), { key: "Enter", altKey: true });
      expect(useFilterStore.getState().filter.archivedMode).toBe("exclude");
      fireEvent.change(box(), { target: { value: "archivedPill" } });
      fireEvent.click(switchOption("archivedPill", "search.switchState.exclude"), { altKey: true });
      expect(useFilterStore.getState().filter.archivedMode).toBe("inactive");
    });

    it("treats Shift on a switch as a plain pick", () => {
      render(<FilterSearchModal onClose={vi.fn()} />);
      fireEvent.change(box(), { target: { value: "backlog" } });
      fireEvent.click(switchOption("backlogPill", "search.switchState.inactive"), { shiftKey: true });
      expect(useFilterStore.getState().filter.backlogMode).toBe("include");
    });

    it("offers no Private Mode result: Private is the menu's switch", () => {
      render(<FilterSearchModal onClose={vi.fn()} />);
      fireEvent.change(box(), { target: { value: "private" } });
      expect(screen.queryByRole("option", { name: /privateMode/ })).not.toBeInTheDocument();
    });

    it("offers the Private flag while Private Mode is on: Enter only private, Alt not private", () => {
      useFilterStore.setState({ filter: { ...ALL_FILTER, privateMode: true } });
      render(<FilterSearchModal onClose={vi.fn()} />);
      fireEvent.change(box(), { target: { value: "not_private" } });
      expect(optionLabels()).toEqual(["privateState.private"]);
      fireEvent.keyDown(box(), { key: "Enter", altKey: true });
      expect(useListFilterStore.getState().filter.pills.private).toEqual([{ value: "private", mode: "exclude" }]);
    });

    it("does not offer the Private flag while Private Mode is off", () => {
      render(<FilterSearchModal onClose={vi.fn()} />);
      fireEvent.change(box(), { target: { value: "privateState" } });
      expect(screen.queryByRole("option")).not.toBeInTheDocument();
    });

    it("does not offer the Private flag outside the List View", () => {
      useFilterStore.setState({ filter: { ...ALL_FILTER, privateMode: true } });
      useViewStore.setState({ view: "mindmap" });
      render(<FilterSearchModal onClose={vi.fn()} />);
      fireEvent.change(box(), { target: { value: "privateState" } });
      expect(screen.queryByRole("option")).not.toBeInTheDocument();
    });

    it("shows the row kinds with their state, and toggles one on Enter", () => {
      render(<FilterSearchModal onClose={vi.fn()} />);
      fireEvent.change(box(), { target: { value: "rowKind.commitment" } });
      switchOption("listView:rowKind.commitment", "search.rowKindState.shown");
      fireEvent.keyDown(box(), { key: "Enter", altKey: true });
      expect(useListFilterStore.getState().filter.kinds).toEqual(["task", "expectation"]);
      fireEvent.change(box(), { target: { value: "rowKind.commitment" } });
      switchOption("listView:rowKind.commitment", "search.rowKindState.hidden");
    });

    it("refuses to hide the last kind, with a toast saying why", () => {
      useListFilterStore.setState({ filter: { ...ALL_LIST_FILTER, kinds: ["task"] } });
      useMindmapStore.setState({ pendingToast: null });
      render(<FilterSearchModal onClose={vi.fn()} />);
      fireEvent.change(box(), { target: { value: "rowKind.task" } });
      fireEvent.keyDown(box(), { key: "Enter" });
      expect(useListFilterStore.getState().filter.kinds).toEqual(["task"]);
      expect(useMindmapStore.getState().pendingToast?.message).toBe("rowKindRefused.lastKind");
    });

    it("offers no row kinds outside the List View", () => {
      useViewStore.setState({ view: "mindmap" });
      render(<FilterSearchModal onClose={vi.fn()} />);
      fireEvent.change(box(), { target: { value: "rowKind" } });
      expect(screen.queryByRole("option")).not.toBeInTheDocument();
    });

    it("offers no Backlog in the Plan View, which answers it itself", () => {
      useViewStore.setState({ view: "plan" });
      render(<FilterSearchModal onClose={vi.fn()} />);
      fireEvent.change(box(), { target: { value: "pill" } });
      expect(screen.queryByRole("option", { name: /backlogPill/ })).not.toBeInTheDocument();
      expect(screen.getByRole("option", { name: /archivedPill/ })).toBeInTheDocument();
    });
  });

  it("closes on Esc", () => {
    const onClose = vi.fn();
    render(<FilterSearchModal onClose={onClose} />);
    fireEvent.keyDown(box(), { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("draws no modifier hint line: the cheat-sheet documents the modes", () => {
    render(<FilterSearchModal onClose={vi.fn()} />);
    expect(screen.queryByText(/hint/)).not.toBeInTheDocument();
  });
});

describe("FilterSearchModal — active filters", () => {
  function withActive() {
    useFilterStore.setState({ filter: { ...ALL_FILTER, tagFilters: [{ tagId: storedRowId(1), mode: "all" }] } });
    useListFilterStore.setState({
      filter: { ...ALL_LIST_FILTER, pills: { ...ALL_LIST_FILTER.pills, taskStatus: [{ value: "done", mode: "exclude" }] } },
    });
  }
  const activeGroup = () => screen.getByRole("group", { name: "search.activeHeading" });

  it("lists the active filters first, even with nothing typed", () => {
    withActive();
    render(<FilterSearchModal onClose={vi.fn()} />);
    expect(headings()).toEqual(["search.activeHeading"]);
    expect(within(activeGroup()).getAllByRole("option")).toHaveLength(2);
  });

  it("shows nothing when no filter is active and nothing is typed", () => {
    render(<FilterSearchModal onClose={vi.fn()} />);
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  });

  it("cycles the highlighted one on Enter, and a clicked one, like a chip", () => {
    withActive();
    render(<FilterSearchModal onClose={vi.fn()} />);
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(useFilterStore.getState().filter.tagFilters).toEqual([{ tagId: storedRowId(1), mode: "any" }]);
    fireEvent.click(within(activeGroup()).getAllByRole("option")[1] ?? document.body);
    expect(useListFilterStore.getState().filter.pills.taskStatus).toEqual([{ value: "done", mode: "all" }]);
  });

  it("removes the highlighted one with Delete, reached with the arrows", () => {
    withActive();
    render(<FilterSearchModal onClose={vi.fn()} />);
    fireEvent.keyDown(box(), { key: "ArrowDown" });
    fireEvent.keyDown(box(), { key: "Delete" });
    expect(useListFilterStore.getState().filter.pills.taskStatus).toEqual([]);
    expect(useFilterStore.getState().filter.tagFilters).toHaveLength(1);
  });

  it("leaves Backspace to the query: it removes nothing", () => {
    withActive();
    render(<FilterSearchModal onClose={vi.fn()} />);
    fireEvent.keyDown(box(), { key: "Backspace" });
    expect(useFilterStore.getState().filter.tagFilters).toHaveLength(1);
    expect(useListFilterStore.getState().filter.pills.taskStatus).toHaveLength(1);
  });

  it("keeps the highlight where the keyboard left it while the mouse hovers another", () => {
    withActive();
    render(<FilterSearchModal onClose={vi.fn()} />);
    const [first, second] = within(activeGroup()).getAllByRole("option");
    if (first === undefined || second === undefined) throw new Error("two active filters expected");
    fireEvent.mouseEnter(second);
    expect(first).toHaveAttribute("aria-selected", "true");
    expect(second).toHaveAttribute("aria-selected", "false");
    expect(box()).toHaveAttribute("aria-activedescendant", first.id);
    fireEvent.keyDown(box(), { key: "Delete" });
    expect(useFilterStore.getState().filter.tagFilters).toEqual([]);
    expect(useListFilterStore.getState().filter.pills.taskStatus).toHaveLength(1);
  });

  it("acts on a clicked filter without moving the highlight to it", () => {
    withActive();
    render(<FilterSearchModal onClose={vi.fn()} />);
    const [first, second] = within(activeGroup()).getAllByRole("option");
    if (first === undefined || second === undefined) throw new Error("two active filters expected");
    fireEvent.mouseEnter(second);
    fireEvent.click(second);
    expect(useListFilterStore.getState().filter.pills.taskStatus).toEqual([{ value: "done", mode: "all" }]);
    expect(box()).toHaveAttribute("aria-activedescendant", first.id);
  });

  it("narrows the active filters with the query too", () => {
    withActive();
    render(<FilterSearchModal onClose={vi.fn()} />);
    fireEvent.change(box(), { target: { value: "urg" } });
    expect(within(activeGroup()).getAllByRole("option")).toHaveLength(1);
  });
});

describe("Ctrl+F", () => {
  it("opens the filter search, closing the Filter menu", () => {
    useFilterStore.setState({ popoverOpen: true });
    renderHook(() => useGlobalHotkeys());
    fireEvent.keyDown(window, { code: "KeyF", key: "f", ctrlKey: true });
    expect(useFilterStore.getState().searchOpen).toBe(true);
    expect(useFilterStore.getState().popoverOpen).toBe(false);
  });
});
