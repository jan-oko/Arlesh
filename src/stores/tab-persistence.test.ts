import { legacyStoredId } from "@/utils/legacy-row-id";
import { storedRowId } from "@/test/stored-id";
import { beforeEach, describe, expect, it } from "vitest";
import {
  forgetPersistedTabs, parsePersistedTab, parseTabState, persistedWindowLabels, readPersistedTabs,
  TABS_STORAGE_KEY, windowTabsKey, writePersistedTabs,
} from "./tab-persistence";
import { BOOTSTRAP_WINDOW_LABEL } from "@/api/window-label";
import { reloadTabs, useTabsStore } from "./use-tabs-store";
import { DEFAULT_TAB_STATE } from "./tab-stores";
import { DEFAULT_FILTER } from "@/utils/filter-tree";
import { DEFAULT_LIST_FILTER } from "@/utils/list-filter";
import { ALL_FILTER, ALL_LIST_FILTER } from "@/test/all-filter";

beforeEach(() => {
  localStorage.clear();
  reloadTabs();
});

/** The zustand `persist` envelope every pre-tabs key was written in. */
function writeLegacy(key: string, state: unknown): void {
  localStorage.setItem(key, JSON.stringify({ state, version: 0 }));
}

describe("reading one tab's stored state", () => {
  it("backfills a mindmap filter saved before archivedMode existed", () => {
    // The shape a browser actually held before the Archived pill shipped. Left alone, `archivedMode`
    // came back `undefined` forever: the pill never changed and nothing was ever filtered by it.
    const state = parseTabState({
      subtreeRootId: null,
      view: { view: "mindmap", mindmapOrientation: "horizontal" },
      filter: {
        statusMode: "plan", modeIncludeFlows: true, tagFilters: [],
        showInfo: true, showFlow: true, privateMode: true,
      },
      listFilter: DEFAULT_LIST_FILTER,
    });

    expect(state.filter.archivedMode).toBe("inactive"); // backfilled, not undefined
    expect(state.filter.privateMode).toBe(true); // what was stored still wins
    expect(state.filter.statusMode).toBe("plan");
  });

  it("reads a tab stored before the Zen View existed as showing both of its strips", () => {
    const state = parseTabState({
      subtreeRootId: null,
      view: { view: "list", mindmapOrientation: "vertical", planScopeKind: "day", stepsZoom: 4 },
      filter: DEFAULT_FILTER,
      listFilter: DEFAULT_LIST_FILTER,
    });

    expect(state.view).toEqual({
      view: "list", mindmapOrientation: "vertical", planScopeKind: "day", stepsZoom: 4,
      zenCommitments: true, zenExpectations: true,
    });
  });

  it("keeps a Zen strip a tab hid, and a tab left on the Zen View", () => {
    const state = parseTabState({
      subtreeRootId: null,
      view: { view: "zen", mindmapOrientation: "horizontal", zenCommitments: false, zenExpectations: "yes" },
      filter: DEFAULT_FILTER,
      listFilter: DEFAULT_LIST_FILTER,
    });

    expect(state.view.view).toBe("zen");
    expect(state.view.zenCommitments).toBe(false);
    // Anything but an explicit `false` reads as the default: shown.
    expect(state.view.zenExpectations).toBe(true);
  });

  it("keeps a stored Plan scope, and drops a malformed one and any stored match", () => {
    const read = (planScope: unknown) => parseTabState({
      subtreeRootId: null,
      view: { view: "mindmap", mindmapOrientation: "horizontal" },
      filter: { ...DEFAULT_FILTER, statusMode: "plan", planScope, scopeMatch: "overlapping" },
      listFilter: DEFAULT_LIST_FILTER,
    }).filter;

    expect(read({ kind: "week", date: "2026-09-20" }).planScope).toEqual({ kind: "week", date: "2026-09-20" });
    expect(read({ kind: "week" }).planScope).toBeNull();
    expect(read(undefined).planScope).toBeNull();
    expect(read(null).scopeMatch).toBeUndefined();
  });

  it("drops a Parent pill saved before the dimension was retired", () => {
    const state = parseTabState({
      listFilter: {
        preset: "all",
        pills: {
          parent: [{ value: `goal-${storedRowId(1)}`, mode: "any" }], dependency: [],
          taskStatus: [], goalStatus: [], projectStatus: [], scopeState: [], blocked: [],
        },
      },
    });

    // Not merely hidden: nothing is left narrowing the list that no chip shows and no control
    // clears — and nothing throws on the key either, since it is simply never read.
    expect(state.listFilter).toEqual(ALL_LIST_FILTER);
  });

  it("keeps the pills that still exist while dropping the retired one", () => {
    const state = parseTabState({
      listFilter: {
        preset: "unblock",
        pills: {
          antecedent: [{ value: "aspect-1", mode: "any" }],
          parent: [{ value: `goal-${storedRowId(1)}`, mode: "any" }],
        },
      },
    });

    expect(state.listFilter.preset).toBe("unblock");
    expect(state.listFilter.pills)
      .toEqual({ ...DEFAULT_LIST_FILTER.pills, antecedent: [{ value: "aspect-1", mode: "any" }] });
  });

  /** What an unreadable restored tab reads as: the defaults, on the preset it was stored under. */
  const RESTORED_TAB_FALLBACK = { ...DEFAULT_TAB_STATE, filter: ALL_FILTER, listFilter: ALL_LIST_FILTER };

  it("keeps the preset a restored tab is on", () => {
    for (const preset of ["all", "plan", "start", "do", "backlog"] as const) {
      const state = parseTabState({ filter: { statusMode: preset }, listFilter: { preset, pills: {} } });
      expect(state.filter.statusMode).toBe(preset);
      expect(state.listFilter.preset).toBe(preset);
    }
  });

  it("restores a tab stored on the On Agent option, the shared preset where it was", () => {
    const state = parseTabState({ filter: { statusMode: "start" }, listFilter: { preset: "on_agent", pills: {} } });
    expect(state.filter.statusMode).toBe("start");
    expect(state.listFilter.preset).toBe("on_agent");
  });

  it("reads a restored tab that names no preset as All, the default it was stored under", () => {
    const state = parseTabState({ filter: {}, listFilter: { pills: {} } });
    expect(state.filter.statusMode).toBe("all");
    expect(state.listFilter.preset).toBe("all");
  });

  it("falls back to the defaults for a tab whose stored state is missing or nonsense", () => {
    expect(parseTabState(undefined)).toEqual(RESTORED_TAB_FALLBACK);
    expect(parseTabState("not an object")).toEqual(RESTORED_TAB_FALLBACK);
    expect(parseTabState({ view: 7, filter: null, listFilter: [], subtreeRootId: 42 })).toEqual(RESTORED_TAB_FALLBACK);
  });
});

describe("reading the stored strip", () => {
  it("returns nothing when there is nothing stored", () => {
    localStorage.clear(); // the reload in `beforeEach` has already written the strip back down
    expect(readPersistedTabs(BOOTSTRAP_WINDOW_LABEL)).toBeNull();
  });

  it("returns nothing for a blob that is not a strip at all", () => {
    localStorage.setItem(windowTabsKey(BOOTSTRAP_WINDOW_LABEL), "{ broken");
    expect(readPersistedTabs(BOOTSTRAP_WINDOW_LABEL)).toBeNull();
    localStorage.setItem(windowTabsKey(BOOTSTRAP_WINDOW_LABEL), JSON.stringify({ tabs: "some" }));
    expect(readPersistedTabs(BOOTSTRAP_WINDOW_LABEL)).toBeNull();
    localStorage.setItem(windowTabsKey(BOOTSTRAP_WINDOW_LABEL), JSON.stringify({ tabs: [] }));
    expect(readPersistedTabs(BOOTSTRAP_WINDOW_LABEL)).toBeNull();
  });

  it("skips a tab with no id and keeps the rest", () => {
    localStorage.setItem(windowTabsKey(BOOTSTRAP_WINDOW_LABEL), JSON.stringify({
      activeTabId: "b",
      tabs: [{ title: "nameless" }, { id: "b", title: "CODE", state: DEFAULT_TAB_STATE }],
    }));

    const stored = readPersistedTabs(BOOTSTRAP_WINDOW_LABEL);
    expect(stored?.tabs.map((tab) => tab.id)).toEqual(["b"]);
    expect(stored?.activeTabId).toBe("b");
  });

  it("falls back to the first tab when the stored active one is gone", () => {
    localStorage.setItem(windowTabsKey(BOOTSTRAP_WINDOW_LABEL), JSON.stringify({
      activeTabId: "deleted",
      tabs: [{ id: "a", title: null, state: DEFAULT_TAB_STATE }],
    }));

    expect(readPersistedTabs(BOOTSTRAP_WINDOW_LABEL)?.activeTabId).toBe("a");
  });
});

/**
 * The migration every existing user goes through exactly once. The blobs below are the real
 * pre-tabs keys, written in the shape the three old stores persisted them in — the assertion is
 * that opening the app after tabs land hands that session back as one tab, not a blank board.
 */
describe("a session saved before tabs existed", () => {
  beforeEach(() => {
    localStorage.clear();
    writeLegacy("arlesh-view", { view: "list", mindmapOrientation: "vertical", pathHeaderIcons: false });
    writeLegacy("arlesh-filter", {
      filter: { statusMode: "start", modeIncludeFlows: true, tagFilters: [{ tagId: storedRowId(5), mode: "any" }], showInfo: true, showFlow: false, privateMode: true },
    });
    writeLegacy("arlesh-list-filter", {
      filter: {
        preset: "unblock",
        // A retired dimension beside a live one, as a real pre-tabs blob would carry it.
        pills: {
          parent: [{ value: `goal-${storedRowId(1)}`, mode: "all" }],
          antecedent: [{ value: "project-1", mode: "all" }],
        },
      },
    });
    reloadTabs();
  });

  it("comes back as exactly one tab", () => {
    expect(useTabsStore.getState().tabs).toHaveLength(1);
  });

  it("brings back the view and branch orientation it was left in", () => {
    const tab = useTabsStore.getState().tabs[0];
    expect(tab?.stores.view.getState()).toMatchObject({ view: "list", mindmapOrientation: "vertical" });
  });

  it("brings back the mindmap filter, including a field the old blob never had", () => {
    const filter = useTabsStore.getState().tabs[0]?.stores.filter.getState().filter;
    expect(filter?.statusMode).toBe("start");
    expect(filter?.tagFilters).toEqual([{ tagId: storedRowId(5), mode: "any" }]);
    expect(filter?.privateMode).toBe(true);
    expect(filter?.archivedMode).toBe("inactive");
  });

  it("brings back the List View filter, with its pill map rebuilt to today's dimensions", () => {
    const listFilter = useTabsStore.getState().tabs[0]?.stores.listFilter.getState().filter;
    expect(listFilter?.preset).toBe("unblock");
    expect(listFilter?.pills)
      .toEqual({ ...DEFAULT_LIST_FILTER.pills, antecedent: [{ value: "project-1", mode: "all" }] });
  });

  it("starts at the whole tree, which is where a pre-tabs session always reopened", () => {
    expect(useTabsStore.getState().tabs[0]?.stores.mindmap.getState().subtreeRootId).toBeNull();
    expect(useTabsStore.getState().tabs[0]?.title).toBeNull();
  });
});

describe("a first run with nothing stored at all", () => {
  it("opens one default tab rather than an empty strip", () => {
    const { tabs, activeTabId } = useTabsStore.getState();
    expect(tabs).toHaveLength(1);
    expect(tabs[0]?.id).toBe(activeTabId);
    expect(tabs[0]?.stores.filter.getState().filter).toEqual(DEFAULT_FILTER);
  });
});

describe("a strip written by this build", () => {
  it("comes back with every tab's root, view and filters", () => {
    const first = useTabsStore.getState().tabs[0];
    first?.stores.mindmap.getState().enterSubtree("project-1");
    useTabsStore.getState().setTabTitle(first?.id ?? "", "CODE");
    const second = useTabsStore.getState().openTab();
    useTabsStore.getState().tabs[1]?.stores.filter.getState().setStatusMode("do");
    useTabsStore.getState().tabs[1]?.stores.view.getState().setView("list");

    reloadTabs();

    const { tabs, activeTabId } = useTabsStore.getState();
    expect(tabs).toHaveLength(2);
    expect(tabs[0]?.title).toBe("CODE");
    expect(tabs[0]?.stores.mindmap.getState().subtreeRootId).toBe("project-1");
    expect(tabs[1]?.stores.filter.getState().filter.statusMode).toBe("do");
    expect(tabs[1]?.stores.view.getState().view).toBe("list");
    expect(activeTabId).toBe(second);
  });

  it("does not bring back the selection, collapsed nodes or canvas position", () => {
    const tab = useTabsStore.getState().tabs[0];
    tab?.stores.mindmap.getState().selectNode(`task-${storedRowId(1)}`);
    tab?.stores.mindmap.getState().toggleCollapsed(`goal-${storedRowId(2)}`);
    tab?.stores.panZoom.getState().setTransform({ x: 300, y: 50, scale: 2 });
    // A change that *is* persisted, so the strip is written down with the working state live.
    tab?.stores.view.getState().setView("list");

    reloadTabs();

    const restored = useTabsStore.getState().tabs[0];
    expect(restored?.stores.view.getState().view).toBe("list");
    expect(restored?.stores.mindmap.getState().selectedNodeId).toBeNull();
    expect(restored?.stores.mindmap.getState().collapsedNodeIds.size).toBe(0);
    expect(restored?.stores.panZoom.getState().transform).toBeNull();
  });
});

describe("a tab's List View row kinds", () => {
  it("come back per tab: hiding a kind in one tab leaves the other showing every kind", () => {
    useTabsStore.getState().openTab();
    useTabsStore.getState().tabs[1]?.stores.listFilter.getState().toggleKind("commitment");

    reloadTabs();

    const { tabs } = useTabsStore.getState();
    expect(tabs[0]?.stores.listFilter.getState().filter.kinds).toEqual(["task", "commitment", "expectation"]);
    expect(tabs[1]?.stores.listFilter.getState().filter.kinds).toEqual(["task", "expectation"]);
  });

  it("read as every kind for a tab stored before the selector existed", () => {
    const state = parseTabState({ listFilter: { preset: "do", pills: {} } });
    expect(state.listFilter.kinds).toEqual(["task", "commitment", "expectation"]);
    expect(state.listFilter.preset).toBe("do");
  });

  it("read as every kind when the stored selection would show none", () => {
    expect(parseTabState({ listFilter: { preset: "all", kinds: [], pills: {} } }).listFilter.kinds)
      .toEqual(["task", "commitment", "expectation"]);
  });
});

describe("a tab's name in storage", () => {
  it("comes back with the tab", () => {
    const id = useTabsStore.getState().tabs[0]?.id ?? "";
    useTabsStore.getState().setTabTitle(id, "CODE");
    useTabsStore.getState().renameTab(id, "Today");

    reloadTabs();

    expect(useTabsStore.getState().tabs[0]?.customTitle).toBe("Today");
    expect(useTabsStore.getState().tabs[0]?.title).toBe("CODE");
  });

  it("reads a strip written before tabs could be named as tabs with no names", () => {
    // Exactly the shape the key held before `customTitle` existed. Left unhandled it rehydrates as
    // `undefined`, which is neither a name nor the absence of one.
    localStorage.setItem(windowTabsKey(BOOTSTRAP_WINDOW_LABEL), JSON.stringify({
      activeTabId: "tab-1",
      tabs: [{ id: "tab-1", title: "CODE", state: { subtreeRootId: "project-1" } }],
    }));

    const stored = readPersistedTabs(BOOTSTRAP_WINDOW_LABEL);

    expect(stored?.tabs[0]?.customTitle).toBeNull();
    expect(stored?.tabs[0]?.title).toBe("CODE");
  });

  it("gives a tab restored from that older strip its derived label", () => {
    localStorage.setItem(windowTabsKey(BOOTSTRAP_WINDOW_LABEL), JSON.stringify({
      activeTabId: "tab-1",
      tabs: [{ id: "tab-1", title: "CODE", state: { subtreeRootId: "project-1" } }],
    }));

    reloadTabs();

    expect(useTabsStore.getState().tabs[0]?.customTitle).toBeNull();
  });
});

describe("an opened habit history", () => {
  it("comes back open", () => {
    const state = parseTabState({ expandedHabitGroupIds: [`habitrun-${storedRowId(7)}-virtual`, `habitrun-${storedRowId(9)}-virtual`] });

    expect(state.expandedHabitGroupIds).toEqual([`habitrun-${storedRowId(7)}-virtual`, `habitrun-${storedRowId(9)}-virtual`]);
  });

  it("reads as none for a tab written before histories could be opened", () => {
    const state = parseTabState({ subtreeRootId: "project-1" });

    expect(state.expandedHabitGroupIds).toEqual([]);
  });

  it("drops anything stored under the key that is not a node id", () => {
    const state = parseTabState({ expandedHabitGroupIds: [`habitrun-${storedRowId(7)}-virtual`, 4, null] });

    expect(state.expandedHabitGroupIds).toEqual([`habitrun-${storedRowId(7)}-virtual`]);
  });

  it("survives a reload of the whole strip", () => {
    localStorage.setItem(windowTabsKey(BOOTSTRAP_WINDOW_LABEL), JSON.stringify({
      activeTabId: "tab-1",
      tabs: [{ id: "tab-1", title: null, customTitle: null, pinned: false, saved: null, state: { expandedHabitGroupIds: [`habitrun-${storedRowId(7)}-virtual`] } }],
    }));

    reloadTabs();

    expect(useTabsStore.getState().tabs[0]?.stores.mindmap.getState().expandedHabitGroupIds)
      .toEqual(new Set([`habitrun-${storedRowId(7)}-virtual`]));
  });

  it("is written down as soon as it is opened", () => {
    reloadTabs();
    const tab = useTabsStore.getState().tabs[0];

    tab?.stores.mindmap.getState().toggleGroupExpanded(`habitrun-${storedRowId(7)}-virtual`);

    expect(readPersistedTabs(BOOTSTRAP_WINDOW_LABEL)?.tabs[0]?.state.expandedHabitGroupIds).toEqual([`habitrun-${storedRowId(7)}-virtual`]);
  });
});

describe("one stored strip per window", () => {
  /** A strip with a single tab carrying `title`, in the shape storage holds. */
  function strip(title: string) {
    return {
      activeTabId: "tab-1",
      tabs: [{ id: "tab-1", title, customTitle: null, pinned: false, saved: null, state: DEFAULT_TAB_STATE }],
    };
  }

  it("keeps two windows' tabs apart in the one shared store", () => {
    writePersistedTabs("main", strip("Mine"));
    writePersistedTabs("board-a", strip("Theirs"));

    expect(readPersistedTabs("main")?.tabs[0]?.title).toBe("Mine");
    expect(readPersistedTabs("board-a")?.tabs[0]?.title).toBe("Theirs");
  });

  it("writes each window under a key named after it", () => {
    forgetPersistedTabs(BOOTSTRAP_WINDOW_LABEL);
    writePersistedTabs("board-a", strip("Theirs"));

    expect(localStorage.getItem(windowTabsKey("board-a"))).not.toBeNull();
    expect(localStorage.getItem(windowTabsKey("main"))).toBeNull();
  });

  it("gives the bootstrap window the strip stored before windows existed", () => {
    forgetPersistedTabs(BOOTSTRAP_WINDOW_LABEL);
    localStorage.setItem(TABS_STORAGE_KEY, JSON.stringify(strip("From before")));

    expect(readPersistedTabs(BOOTSTRAP_WINDOW_LABEL)?.tabs[0]?.title).toBe("From before");
  });

  it("does not hand that strip to a torn-off window", () => {
    forgetPersistedTabs(BOOTSTRAP_WINDOW_LABEL);
    localStorage.setItem(TABS_STORAGE_KEY, JSON.stringify(strip("From before")));

    expect(readPersistedTabs("board-a")).toBeNull();
  });

  it("prefers the bootstrap window's own strip over the pre-windows one", () => {
    forgetPersistedTabs(BOOTSTRAP_WINDOW_LABEL);
    localStorage.setItem(TABS_STORAGE_KEY, JSON.stringify(strip("From before")));
    writePersistedTabs(BOOTSTRAP_WINDOW_LABEL, strip("From now"));

    expect(readPersistedTabs(BOOTSTRAP_WINDOW_LABEL)?.tabs[0]?.title).toBe("From now");
  });

  it("forgets a closed window's strip and leaves the others alone", () => {
    writePersistedTabs("main", strip("Mine"));
    writePersistedTabs("board-a", strip("Theirs"));

    forgetPersistedTabs("board-a");

    expect(readPersistedTabs("board-a")).toBeNull();
    expect(readPersistedTabs("main")?.tabs[0]?.title).toBe("Mine");
  });

  it("lists the windows that have a strip, and nothing else in the store", () => {
    writePersistedTabs("main", strip("Mine"));
    writePersistedTabs("board-a", strip("Theirs"));
    localStorage.setItem("arlesh-theme", "dark");

    expect(persistedWindowLabels().sort()).toEqual(["board-a", "main"]);
  });
});

describe("a tab handed over by another window", () => {
  it("reads back as the tab that was sent", () => {
    const sent = { id: "tab-9", title: "Bugfixes", customTitle: "Left", pinned: true, saved: null, state: DEFAULT_TAB_STATE };

    const received = parsePersistedTab(JSON.parse(JSON.stringify(sent)));

    expect(received?.id).toBe("tab-9");
    expect(received?.title).toBe("Bugfixes");
    expect(received?.customTitle).toBe("Left");
    expect(received?.pinned).toBe(true);
  });

  it("is refused when it carries no id, rather than opening a tab nothing can explain", () => {
    expect(parsePersistedTab({ title: "Bugfixes" })).toBeNull();
    expect(parsePersistedTab("a tab, honest")).toBeNull();
    expect(parsePersistedTab(null)).toBeNull();
  });

  it("opens after the active tab and takes the focus", () => {
    reloadTabs();
    const before = useTabsStore.getState().tabs[0]?.id;

    useTabsStore.getState().adoptTab({
      id: "tab-9", title: "Arrived", customTitle: null, pinned: false, saved: null, state: DEFAULT_TAB_STATE,
    });

    const { tabs, activeTabId } = useTabsStore.getState();
    expect(tabs.map((tab) => tab.id)).toEqual([before, "tab-9"]);
    expect(activeTabId).toBe("tab-9");
  });

  it("does not add a tab it already holds, so a hand-over delivered twice makes one tab", () => {
    reloadTabs();
    const existing = useTabsStore.getState().tabs[0];

    useTabsStore.getState().adoptTab({
      id: existing?.id ?? "", title: "Back again", customTitle: null, pinned: false, saved: null, state: DEFAULT_TAB_STATE,
    });

    const { tabs, activeTabId } = useTabsStore.getState();
    expect(tabs).toHaveLength(1);
    expect(activeTabId).toBe(existing?.id);
  });
});

describe("a strip saved before row ids were UUIDs", () => {
  it("carries a subtree root, an opened habit run and a tag filter over to the ids the rows have now", () => {
    const state = parseTabState({
      subtreeRootId: "task-12",
      expandedHabitGroupIds: ["habitrun-7-virtual"],
      filter: { tagFilters: [{ tagId: 5, mode: "any" }] },
    });
    expect(state.subtreeRootId).toBe(`task-${legacyStoredId("task", 12)}`);
    expect(state.expandedHabitGroupIds).toEqual([`habitrun-${legacyStoredId("flow", 7)}-virtual`]);
    expect(state.filter.tagFilters).toEqual([{ tagId: legacyStoredId("domain", 5), mode: "any" }]);
  });

  it("leaves a key that is already a UUID key alone", () => {
    const key = `goal-${storedRowId(2)}`;
    expect(parseTabState({ subtreeRootId: key }).subtreeRootId).toBe(key);
  });
});

describe("pins in a stored strip", () => {
  /** A strip as a build from before pins wrote it: no `pinned` on any tab. */
  const beforePins = {
    activeTabId: "two",
    tabs: [
      { id: "one", title: null, customTitle: "Today", state: DEFAULT_TAB_STATE },
      { id: "two", title: "CODE", customTitle: null, state: { ...DEFAULT_TAB_STATE, subtreeRootId: "project-1" } },
      { id: "three", title: null, customTitle: null, state: DEFAULT_TAB_STATE },
    ],
  };

  it("restores a strip from before pins with every tab, in its order, none pinned", () => {
    localStorage.setItem(windowTabsKey("main"), JSON.stringify(beforePins));

    const strip = readPersistedTabs("main");

    expect(strip?.tabs).toEqual(beforePins.tabs.map((tab) => ({ ...tab, pinned: false, saved: null })));
    expect(strip?.activeTabId).toBe("two");
  });

  it("reads anything but true as not pinned", () => {
    expect(parsePersistedTab({ id: "a", pinned: "yes" })?.pinned).toBe(false);
    expect(parsePersistedTab({ id: "a", pinned: 1 })?.pinned).toBe(false);
  });

  it("puts a pinned tab stored out of place back among the pinned ones", () => {
    const [one, two, three] = beforePins.tabs;
    localStorage.setItem(windowTabsKey("main"), JSON.stringify({
      activeTabId: "one",
      tabs: [one, two, { ...three, pinned: true, saved: null }],
    }));

    const strip = readPersistedTabs("main");

    expect(strip?.tabs.map((tab) => tab.id)).toEqual(["three", "one", "two"]);
    expect(strip?.activeTabId).toBe("one");
  });
});

describe("the scope a stored tab follows", () => {
  const stored = (planScopeFollows: unknown) =>
    parseTabState({ filter: { planScope: { kind: "week", date: "2026-12-27" }, planScopeFollows } }).filter;

  it("is kept", () => {
    expect(stored("week").planScopeFollows).toBe("week");
  });

  it.each(["fortnight", "part_of_day", "exact", 3, null])("is dropped when it is %s", (value) => {
    expect("planScopeFollows" in stored(value)).toBe(false);
  });
});
