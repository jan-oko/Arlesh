import { renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useCurrentScopes } from "./use-current-scopes";
import { reloadTabs, useTabsStore } from "@/stores/use-tabs-store";
import { freshTabState, readPersistedTabs, windowTabsKey } from "@/stores/tab-persistence";
import { BOOTSTRAP_WINDOW_LABEL } from "@/api/window-label";
import { DEFAULT_FILTER, type FilterState } from "@/utils/filter-tree";
import type { ScopeKey } from "@/api/scopes";

const OLD_WEEK: ScopeKey = { kind: "week", date: "2026-12-27" };
const NEW_WEEK: ScopeKey = { kind: "week", date: "2027-01-03" };
const FOLLOWING: FilterState = { ...DEFAULT_FILTER, planScope: OLD_WEEK, planScopeFollows: "week" };

function openFollowing(): string {
  return useTabsStore.getState().openTab({ ...freshTabState(), filter: FOLLOWING });
}

function scopeOf(id: string): ScopeKey | null | undefined {
  return useTabsStore.getState().tabs.find((tab) => tab.id === id)?.stores.filter.getState().filter.planScope;
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(new Date(2027, 0, 3, 1, 59, 30));
  localStorage.clear();
  reloadTabs();
});

afterEach(() => { vi.useRealTimers(); });

describe("useCurrentScopes", () => {
  it("moves a following tab on as the week turns, and writes it down", () => {
    const id = openFollowing();
    renderHook(() => useCurrentScopes());
    expect(scopeOf(id)).toEqual(OLD_WEEK);

    vi.advanceTimersByTime(31_000);

    expect(scopeOf(id)).toEqual(NEW_WEEK);
    expect(localStorage.getItem(windowTabsKey(BOOTSTRAP_WINDOW_LABEL))).toContain("2027-01-03");
  });

  it("moves a hidden tab too, and leaves a fixed scope alone", () => {
    const hidden = openFollowing();
    const fixed = useTabsStore.getState().openTab({ ...freshTabState(), filter: { ...DEFAULT_FILTER, planScope: OLD_WEEK } });
    renderHook(() => useCurrentScopes());

    vi.advanceTimersByTime(31_000);

    expect(useTabsStore.getState().activeTabId).toBe(fixed);
    expect(scopeOf(hidden)).toEqual(NEW_WEEK);
    expect(scopeOf(fixed)).toEqual(OLD_WEEK);
  });

  it.each([
    ["is shown again", () => document.dispatchEvent(new Event("visibilitychange"))],
    ["is focused again", () => window.dispatchEvent(new Event("focus"))],
    ["runs its next timer", () => { vi.advanceTimersByTime(60_000); }],
  ])("catches up when a window that slept through the boundary %s", (_name, wake) => {
    const id = openFollowing();
    renderHook(() => useCurrentScopes());
    // The clock jumps and no timer has run: what a suspended machine looks like.
    vi.setSystemTime(new Date(2027, 0, 5, 9, 0));

    wake();

    expect(scopeOf(id)).toEqual(NEW_WEEK);
  });

  it("stops when unmounted", () => {
    const id = openFollowing();
    const { unmount } = renderHook(() => useCurrentScopes());
    unmount();

    vi.advanceTimersByTime(120_000);

    expect(scopeOf(id)).toEqual(OLD_WEEK);
    expect(vi.getTimerCount()).toBe(0);
  });
});

describe("a restored strip from last week", () => {
  it("opens its following tab on the current week", () => {
    const id = openFollowing();
    vi.setSystemTime(new Date(2027, 0, 9, 12, 0));

    const restored = readPersistedTabs(BOOTSTRAP_WINDOW_LABEL)?.tabs.find((tab) => tab.id === id);

    expect(restored?.state.filter.planScope).toEqual(NEW_WEEK);
    expect(restored?.state.filter.planScopeFollows).toBe("week");
  });
});
