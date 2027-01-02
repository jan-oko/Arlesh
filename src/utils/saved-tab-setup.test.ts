import { describe, expect, it } from "vitest";
import type { TabState } from "@/stores/tab-stores";
import { DEFAULT_TAB_STATE } from "@/stores/tab-stores";
import type { ViewState } from "@/stores/use-view-store";
import type { FilterState } from "@/utils/filter-tree";
import type { ListFilterState, PillDimension } from "@/utils/list-filter";
import type { ScopeKey } from "@/api/scopes";
import {
  differs, hasAnythingToSave, isGone, nodeKeyOf, placeOf, readSetup, resolveScope, scopeChoiceFor,
  scopeOnUpdate, writeSetup, type SavedContent, type SavedScope, type SetupTab,
} from "./saved-tab-setup";

const HABIT = "01a2d32d-65ce-7f70-9bc8-8b813f44c5eb";
const WEEK: ScopeKey = { kind: "week", date: "2026-12-27" };
const OLD_WEEK: ScopeKey = { kind: "week", date: "2026-12-13" };
const FOLLOWS_WEEK: SavedScope = { kind: "current", scope: "week" };

/** 2 January 2027, a Saturday, on the local clock. */
const NOW = new Date(2027, 0, 2, 12, 0);

const STATE: TabState = {
  ...DEFAULT_TAB_STATE,
  subtreeRootId: "domain-code",
  filter: {
    ...DEFAULT_TAB_STATE.filter,
    tagFilters: [{ tagId: "a", mode: "any" }, { tagId: "b", mode: "exclude" }],
  },
  expandedHabitGroupIds: [`habitrun-${HABIT}-virtual`],
};
const TAB: SetupTab = { customTitle: "Today", state: STATE };

/** What saving `tab` would store. */
function saved(tab: SetupTab = TAB, scope: SavedScope = tab.state.filter.planScope): SavedContent {
  return {
    name: tab.customTitle ?? "",
    place: placeOf(tab.state.subtreeRootId),
    setup: writeSetup(null, tab.state, scope),
  };
}

function withState(change: (state: TabState) => TabState): SetupTab {
  return { ...TAB, state: change(STATE) };
}

const view = (patch: Partial<ViewState>) => (s: TabState) => ({ ...s, view: { ...s.view, ...patch } });
const filter = (patch: Partial<FilterState>) => (s: TabState) => ({ ...s, filter: { ...s.filter, ...patch } });
const list = (patch: Partial<ListFilterState>) => (s: TabState) => ({ ...s, listFilter: { ...s.listFilter, ...patch } });
const pill = (dimension: PillDimension, value: string) => (s: TabState) =>
  list({ pills: { ...s.listFilter.pills, [dimension]: [{ value, mode: "any" }] } })(s);

/** The settings the views add to a filter, which are the app's and never the tab's. */
type AppWide = "scopeMatch" | "startHidesCheckedWaits" | "startShowsStarted" | "doShowsStarted";

type Leaf =
  | "subtreeRootId"
  | `view.${keyof ViewState}`
  | `filter.${Exclude<keyof FilterState, AppWide>}`
  | `listFilter.${Exclude<keyof ListFilterState, "pills">}`
  | `pills.${PillDimension}`;

/** Every leaf of a tab's state with a changed value: a new field does not compile without one. */
const CHANGES = {
  "subtreeRootId": (s) => ({ ...s, subtreeRootId: "domain-other" }),
  "view.view": view({ view: "list" }),
  "view.mindmapOrientation": view({ mindmapOrientation: "vertical" }),
  "view.planScopeKind": view({ planScopeKind: "month" }),
  "view.stepsZoom": view({ stepsZoom: 5 }),
  "view.zenCommitments": view({ zenCommitments: false }),
  "view.zenExpectations": view({ zenExpectations: false }),
  "filter.statusMode": filter({ statusMode: "do" }),
  "filter.modeIncludeFlows": filter({ modeIncludeFlows: false }),
  "filter.tagFilters": filter({ tagFilters: [{ tagId: "a", mode: "all" }] }),
  "filter.showInfo": filter({ showInfo: false }),
  "filter.showFlow": filter({ showFlow: false }),
  "filter.privateMode": filter({ privateMode: true }),
  "filter.archivedMode": filter({ archivedMode: "include" }),
  "filter.backlogMode": filter({ backlogMode: "include" }),
  "filter.delegatedMode": filter({ delegatedMode: "include" }),
  "filter.planScope": filter({ planScope: WEEK }),
  "filter.planScopeFollows": filter({ planScope: WEEK, planScopeFollows: "week" }),
  "filter.showOnAgent": filter({ showOnAgent: true }),
  "filter.showReview": filter({ showReview: true }),
  "listFilter.preset": list({ preset: "unblock" }),
  "listFilter.kinds": list({ kinds: ["task"] }),
  "pills.antecedent": pill("antecedent", "domain-1"),
  "pills.dependency": pill("dependency", "task-1"),
  "pills.taskStatus": pill("taskStatus", "todo"),
  "pills.goalStatus": pill("goalStatus", "active"),
  "pills.projectStatus": pill("projectStatus", "active"),
  "pills.verdict": pill("verdict", "kept"),
  "pills.scopeState": pill("scopeState", "overdue"),
  "pills.blocked": pill("blocked", "blocked"),
  "pills.agentic": pill("agentic", "agentic"),
  "pills.asynchronous": pill("asynchronous", "asynchronous"),
  "pills.private": pill("private", "private"),
} satisfies Record<Leaf, (state: TabState) => TabState>;

describe("differs", () => {
  it("is false for the tab that was saved", () => {
    expect(differs(TAB, saved())).toBe(false);
  });

  it.each(Object.entries(CHANGES))("is true once %s changes", (_leaf, change) => {
    expect(differs(withState(change), saved())).toBe(true);
  });

  it("counts the name, and a tab with none differs", () => {
    expect(differs({ ...TAB, customTitle: "Tomorrow" }, saved())).toBe(true);
    expect(differs({ ...TAB, customTitle: null }, saved())).toBe(true);
  });

  it("does not count the opened Habit histories, though there is something to save", () => {
    const tab = withState((s) => ({ ...s, expandedHabitGroupIds: [] }));

    expect(differs(tab, saved())).toBe(false);
    expect(hasAnythingToSave(tab, saved())).toBe(true);
    expect(hasAnythingToSave(TAB, saved())).toBe(false);
  });

  it("does not count the app's own settings", () => {
    const tab = withState(filter({
      scopeMatch: "overlapping", startHidesCheckedWaits: true, startShowsStarted: false, doShowsStarted: true,
    }));

    expect(differs(tab, saved())).toBe(false);
    expect(writeSetup(null, tab.state, null)).not.toContain("scopeMatch");
  });

  it("compares sets whatever their order", () => {
    const content = saved(withState(list({ kinds: ["task", "commitment"] })));
    const tab = withState((s) => list({ kinds: ["commitment", "task"] })(
      filter({ tagFilters: [...s.filter.tagFilters].reverse() })(s),
    ));

    expect(differs(tab, content)).toBe(false);
  });

  it("reads an optional pill that is off as one that was never there", () => {
    const off = withState(filter({ showOnAgent: false, showReview: false, delegatedMode: "inactive" }));
    const absent = withState((s) => {
      const bare = { ...s.filter };
      delete bare.delegatedMode;
      return { ...s, filter: bare };
    });

    expect(differs(off, saved(absent))).toBe(false);
    expect(differs(absent, saved(off))).toBe(false);
  });

  it("compares following the current week with following it, whatever week the tab shows", () => {
    const following = withState(filter({ planScope: OLD_WEEK, planScopeFollows: "week" }));

    expect(differs(following, saved(following, FOLLOWS_WEEK))).toBe(false);
    expect(differs(withState(filter({ planScope: OLD_WEEK })), saved(following, FOLLOWS_WEEK))).toBe(true);
    expect(differs(following, saved(following, OLD_WEEK))).toBe(true);
  });
});

/** A setup as a newer app might write it: things missing, and things this build does not know. */
const NEWER = JSON.stringify({
  view: { view: "gantt", stepsZoom: "huge", ganttRows: 3 },
  filter: { statusMode: "someday", showRecurring: true, planScope: { kind: "current", scope: "fortnight" } },
  listFilter: { preset: "triage", pills: { mood: [{ value: "good", mode: "any" }] } },
  zoom: 2,
});

describe("a setup from another build", () => {
  const content: SavedContent = { name: "Today", place: null, setup: NEWER };
  /** The tab opening it. */
  const opened: SetupTab = {
    customTitle: "Today",
    state: { ...DEFAULT_TAB_STATE, ...readSetup(NEWER), filter: { ...readSetup(NEWER).filter, planScope: null } },
  };

  it("reads what it does not know as the default", () => {
    const setup = readSetup(NEWER);

    expect(setup.view.view).toBe("mindmap");
    expect(setup.view.mindmapOrientation).toBe("horizontal");
    expect(setup.filter.statusMode).toBe("all");
    expect(setup.filter.planScope).toBeNull();
    expect(setup.listFilter.preset).toBe("all");
  });

  it("shows no difference in the tab that opened it", () => {
    expect(differs(opened, content)).toBe(false);
  });

  it("is written back with all of it kept", () => {
    const written: unknown = JSON.parse(writeSetup(NEWER, opened.state, null));

    expect(written).toEqual({ ...JSON.parse(NEWER), expandedHabitGroupIds: undefined });
  });

  it("replaces only what the tab changed, keeping the rest", () => {
    const changed = view({ view: "zen" })(list({ kinds: ["task"] })(opened.state));

    const written: unknown = JSON.parse(writeSetup(NEWER, changed, null));

    expect(written).toMatchObject({
      view: { view: "zen", stepsZoom: "huge", ganttRows: 3 },
      filter: { statusMode: "someday", showRecurring: true },
      listFilter: { preset: "triage", kinds: ["task"], pills: { mood: [{ value: "good", mode: "any" }] } },
      zoom: 2,
    });
  });

  it("reads a text that is no setup at all as the defaults", () => {
    for (const raw of ["", "not json", "[1]", "null"]) {
      expect(readSetup(raw).view.view).toBe("mindmap");
    }
  });
});

describe("the current scope", () => {
  it.each([
    ["day", "2027-01-02"],
    ["week", "2026-12-27"],
    ["month", "2027-01-01"],
    ["season", "2026-12-01"],
  ] as const)("is offered as the current %s, and resolves back", (scope, date) => {
    const key: ScopeKey = { kind: scope, date };

    expect(scopeChoiceFor(key, NOW)).toEqual({ kind: "current", scope });
    expect(resolveScope({ kind: "current", scope }, NOW)).toEqual(key);
  });

  it.each<ScopeKey>([
    OLD_WEEK,
    { kind: "part_of_day", date: "2027-01-02", part: "noon" },
    { kind: "exact", start: "2027-01-01T00:00:00", end: "2027-01-05T00:00:00" },
  ])("is not offered for another scope, which stays as it is ($kind)", (key) => {
    expect(scopeChoiceFor(key, NOW)).toBeNull();
    expect(resolveScope(key, NOW)).toEqual(key);
  });

  it("offers nothing and resolves to nothing with no scope", () => {
    expect(scopeChoiceFor(null, NOW)).toBeNull();
    expect(resolveScope(null, NOW)).toBeNull();
  });

  it("turns the day at 02:00", () => {
    const today = { kind: "current", scope: "day" } as const;

    expect(resolveScope(today, new Date(2027, 0, 2, 1, 59))).toEqual({ kind: "day", date: "2027-01-01" });
    expect(resolveScope(today, new Date(2027, 0, 2, 2, 0))).toEqual({ kind: "day", date: "2027-01-02" });
  });

  it("turns the week and the month with it", () => {
    const week = { kind: "current", scope: "week" } as const;
    const month = { kind: "current", scope: "month" } as const;

    expect(resolveScope(week, new Date(2027, 0, 3, 1, 59))).toEqual(WEEK);
    expect(resolveScope(week, new Date(2027, 0, 3, 2, 0))).toEqual({ kind: "week", date: "2027-01-03" });
    expect(resolveScope(month, new Date(2027, 1, 1, 1, 59))).toEqual({ kind: "month", date: "2027-01-01" });
    expect(resolveScope(month, new Date(2027, 1, 1, 2, 0))).toEqual({ kind: "month", date: "2027-02-01" });
  });

  describe("on Update", () => {
    const storedAs = (scope: SavedScope) => writeSetup(null, STATE, scope);
    const on = (patch: Partial<FilterState>) => ({ ...STATE.filter, ...patch });

    it("keeps a scope saved as fixed fixed, while the tab is still on it", () => {
      expect(scopeOnUpdate(storedAs(WEEK), on({ planScope: WEEK }), NOW)).toEqual(WEEK);
    });

    it("saves another scope that is current as the current one", () => {
      expect(scopeOnUpdate(storedAs(OLD_WEEK), on({ planScope: WEEK }), NOW)).toEqual(FOLLOWS_WEEK);
    });

    it("keeps following for a tab that follows, even before it has moved on", () => {
      const filterNow = on({ planScope: OLD_WEEK, planScopeFollows: "week" });

      expect(scopeOnUpdate(storedAs(FOLLOWS_WEEK), filterNow, NOW)).toEqual(FOLLOWS_WEEK);
    });

    it("saves any other scope, or none, as it is", () => {
      expect(scopeOnUpdate(storedAs(FOLLOWS_WEEK), on({ planScope: OLD_WEEK }), NOW)).toEqual(OLD_WEEK);
      expect(scopeOnUpdate(storedAs(WEEK), on({ planScope: null }), NOW)).toBeNull();
    });
  });
});

describe("a place", () => {
  it("is a node's kind and id, split at the first dash", () => {
    expect(placeOf(`task-${HABIT}`)).toEqual({ kind: "task", id: HABIT });
    expect(placeOf(null)).toBeNull();
  });

  it.each([`task-${HABIT}`, HABIT, `habitrun-${HABIT}-week-2026-12-27-virtual`, null])(
    "gives back the key it came from (%s)", (key) => {
      expect(nodeKeyOf(placeOf(key))).toBe(key);
    });

  const board = new Set([`task-1`, `flow-${HABIT}`]);

  it("is not gone for the whole board, or a node the board holds", () => {
    expect(isGone(null, board)).toBe(false);
    expect(isGone(placeOf("task-1"), board)).toBe(false);
  });

  it("is gone once the board no longer holds or derives its node", () => {
    expect(isGone(placeOf("task-2"), board)).toBe(true);
  });

  it("judges a folded run of Habit history by its Habit", () => {
    expect(isGone(placeOf(`habitrun-${HABIT}-virtual`), board)).toBe(false);
    expect(isGone(placeOf(`habitrun-${HABIT}-month-2026-12-01-virtual`), new Set(["task-1"]))).toBe(true);
  });
});
