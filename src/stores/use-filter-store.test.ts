import { beforeEach, describe, expect, it } from "vitest";
import { useFilterStore } from "./use-filter-store";
import { DEFAULT_FILTER } from "@/utils/filter-tree";
import type { FilterState } from "@/utils/filter-tree";
import { storedRowId } from "@/test/stored-id";

beforeEach(() => {
  useFilterStore.setState({ filter: DEFAULT_FILTER });
  localStorage.clear();
});

describe("cycleArchivedMode", () => {
  it("cycles Inactive -> Include -> Exclude -> Inactive", () => {
    expect(useFilterStore.getState().filter.archivedMode).toBe("inactive");
    useFilterStore.getState().cycleArchivedMode();
    expect(useFilterStore.getState().filter.archivedMode).toBe("include");
    useFilterStore.getState().cycleArchivedMode();
    expect(useFilterStore.getState().filter.archivedMode).toBe("exclude");
    useFilterStore.getState().cycleArchivedMode();
    expect(useFilterStore.getState().filter.archivedMode).toBe("inactive");
  });
});

describe("reset", () => {
  it("goes back to the Plan preset", () => {
    useFilterStore.getState().setStatusMode("all");
    useFilterStore.getState().reset();
    expect(useFilterStore.getState().filter.statusMode).toBe("plan");
  });
});

describe("cycleDelegatedMode", () => {
  it("cycles off -> include -> exclude -> off, a restored tab from before the pill reading as off", () => {
    const restored: FilterState = { ...DEFAULT_FILTER };
    delete restored.delegatedMode;
    useFilterStore.setState({ filter: restored });
    const modes: string[] = [];
    for (let step = 0; step < 3; step += 1) {
      useFilterStore.getState().cycleDelegatedMode();
      modes.push(useFilterStore.getState().filter.delegatedMode ?? "");
    }
    expect(modes).toEqual(["include", "exclude", "inactive"]);
  });
});

describe("tag filters", () => {
  it("adds a tag in the mode it is given, once", () => {
    useFilterStore.getState().addTagFilter(storedRowId(3), "exclude");
    useFilterStore.getState().addTagFilter(storedRowId(3), "all");
    expect(useFilterStore.getState().filter.tagFilters).toEqual([{ tagId: storedRowId(3), mode: "exclude" }]);
  });

  it("cycles a tag All → Any → Not → All", () => {
    useFilterStore.getState().addTagFilter(storedRowId(3), "all");
    const modes: string[] = [];
    for (let step = 0; step < 3; step += 1) {
      useFilterStore.getState().cycleTagFilter(storedRowId(3));
      modes.push(useFilterStore.getState().filter.tagFilters[0]?.mode ?? "");
    }
    expect(modes).toEqual(["any", "exclude", "all"]);
  });
});

describe("switch setters", () => {
  it("sets Archived, Backlog and Private outright", () => {
    useFilterStore.getState().setArchivedMode("exclude");
    useFilterStore.getState().setBacklogMode("include");
    useFilterStore.getState().setPrivateMode(true);
    const { archivedMode, backlogMode, privateMode } = useFilterStore.getState().filter;
    expect({ archivedMode, backlogMode, privateMode }).toEqual({ archivedMode: "exclude", backlogMode: "include", privateMode: true });
  });
});

describe("a scope that follows the current one", () => {
  const week = { kind: "week", date: "2026-12-27" } as const;

  it.each([
    ["another scope", { kind: "week", date: "2026-12-13" } as const],
    ["the same scope", week],
    ["no scope", null],
  ])("stops following once the user picks %s", (_name, scope) => {
    useFilterStore.setState({ filter: { ...DEFAULT_FILTER, planScope: week, planScopeFollows: "week" } });

    useFilterStore.getState().setPlanScope(scope);

    expect(useFilterStore.getState().filter).toEqual({ ...DEFAULT_FILTER, planScope: scope });
    expect("planScopeFollows" in useFilterStore.getState().filter).toBe(false);
  });
});
