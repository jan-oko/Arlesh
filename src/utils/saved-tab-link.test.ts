import { describe, expect, it } from "vitest";
import { DEFAULT_TAB_STATE, type TabState } from "@/stores/tab-stores";
import { differs, type SavedContent } from "@/utils/saved-tab-setup";
import {
  followed, newContent, rejoinedScope, tabStateOf, updatedContent,
} from "./saved-tab-link";

/** A Saturday noon; the week began on Sunday the 27th of December. */
const NOW = new Date(2027, 0, 2, 12, 0);
const THIS_WEEK = { kind: "week", date: "2026-12-27" } as const;
const nothingGone = () => false;

function state(overrides: Partial<TabState> = {}): TabState {
  return { ...DEFAULT_TAB_STATE, subtreeRootId: "task-1", ...overrides };
}

function saved(name = "Bugs", tab = state()): SavedContent {
  return newContent(tab, name, tab.filter.planScope);
}

const matching = (content: SavedContent) => ({ customTitle: content.name, state: tabStateOf(content, NOW) });

describe("a tab hearing a newer version", () => {
  const base = saved();
  const next = saved("Bugs", state({ subtreeRootId: "task-2", view: { ...DEFAULT_TAB_STATE.view, view: "list" } }));

  it("does nothing for the version it already has", () => {
    expect(followed(matching(base), base, { ...base }, nothingGone, NOW)).toBeNull();
  });

  it("takes the new setup when it still matched, keeping its opened histories", () => {
    const tab = matching(base);
    tab.state = { ...tab.state, expandedHabitGroupIds: ["habitrun-9"] };
    const result = followed(tab, base, next, nothingGone, NOW);
    expect(result?.state?.subtreeRootId).toBe("task-2");
    expect(result?.state?.view.view).toBe("list");
    expect(result?.state?.expandedHabitGroupIds).toEqual(["habitrun-9"]);
    expect(result?.base).toEqual(next);
  });

  it("stays as it is when it was changed here, and remembers the new version", () => {
    const tab = matching(base);
    tab.state = { ...tab.state, view: { ...tab.state.view, view: "zen" } };
    expect(followed(tab, base, next, nothingGone, NOW)).toEqual({ base: next, customTitle: "Bugs", state: null });
  });

  it("follows a new name if it was still called by the old one", () => {
    const tab = matching(base);
    tab.state = { ...tab.state, view: { ...tab.state.view, view: "zen" } };
    const renamed = { ...base, name: "Defects" };
    expect(followed(tab, base, renamed, nothingGone, NOW)?.customTitle).toBe("Defects");
    expect(followed({ ...tab, customTitle: "Mine" }, base, renamed, nothingGone, NOW)?.customTitle).toBe("Mine");
  });

  it("is never moved to a place that is gone", () => {
    const result = followed(matching(base), base, next, () => true, NOW);
    expect(result?.state?.subtreeRootId).toBe("task-1");
    expect(result?.state?.view.view).toBe("list");
  });

  it("decides the same however many updates it missed", () => {
    const later = { ...next, name: "Third" };
    const result = followed(matching(base), base, later, nothingGone, NOW);
    expect(result?.customTitle).toBe("Third");
    expect(result?.state?.subtreeRootId).toBe("task-2");
  });
});

describe("the current scope", () => {
  const current = newContent(state(), "Week", { kind: "current", scope: "week" });

  it("opens on today's and is followed", () => {
    const filter = tabStateOf(current, NOW).filter;
    expect(filter.planScope).toEqual(THIS_WEEK);
    expect(filter.planScopeFollows).toBe("week");
  });

  it("is followed again when picked again, and only then", () => {
    const picked = { ...tabStateOf(current, NOW).filter, planScope: THIS_WEEK };
    delete picked.planScopeFollows;
    expect(rejoinedScope(picked, current, NOW).planScopeFollows).toBe("week");
    const other = { ...picked, planScope: { kind: "week", date: "2026-12-06" } as const };
    expect(rejoinedScope(other, current, NOW)).toBe(other);
    expect(rejoinedScope(picked, saved(), NOW)).toBe(picked);
  });

  it("stays fixed on Update when it was saved as fixed", () => {
    const tab = state({ filter: { ...DEFAULT_TAB_STATE.filter, planScope: THIS_WEEK } });
    const fixed = newContent(tab, "Fixed", THIS_WEEK);
    const written = updatedContent(tab, "Fixed", fixed, NOW);
    expect(tabStateOf(written, NOW).filter.planScopeFollows).toBeUndefined();
    expect(differs({ customTitle: "Fixed", state: tab }, written)).toBe(false);
  });
});
