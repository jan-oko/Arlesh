import { describe, expect, it } from "vitest";
import { DEFAULT_FILTER, type FilterState } from "@/utils/filter-tree";
import { currentScopeKey, followCurrent, msToDayTurn } from "./current-scope";

/** 2 January 2027 is a Saturday: its week began on 27 December, and 3 January opens the next. */
const BEFORE_TURN = new Date(2027, 0, 3, 1, 59);
const AFTER_TURN = new Date(2027, 0, 3, 2, 0);

const LAST_WEEK: FilterState = {
  ...DEFAULT_FILTER, planScope: { kind: "week", date: "2026-12-27" }, planScopeFollows: "week",
};

describe("currentScopeKey", () => {
  it("turns the day at 02:00 on the local clock", () => {
    expect(currentScopeKey("day", BEFORE_TURN)).toEqual({ kind: "day", date: "2027-01-02" });
    expect(currentScopeKey("day", AFTER_TURN)).toEqual({ kind: "day", date: "2027-01-03" });
  });

  it("turns the week, month and season with it", () => {
    expect(currentScopeKey("week", BEFORE_TURN)).toEqual({ kind: "week", date: "2026-12-27" });
    expect(currentScopeKey("week", AFTER_TURN)).toEqual({ kind: "week", date: "2027-01-03" });
    expect(currentScopeKey("month", new Date(2027, 1, 1, 1, 59))).toEqual({ kind: "month", date: "2027-01-01" });
    expect(currentScopeKey("season", new Date(2027, 2, 1, 2, 0))).toEqual({ kind: "season", date: "2027-03-01" });
  });
});

describe("followCurrent", () => {
  it("moves a filter that follows on to the current scope", () => {
    expect(followCurrent(LAST_WEEK, AFTER_TURN).planScope).toEqual({ kind: "week", date: "2027-01-03" });
    expect(followCurrent(LAST_WEEK, AFTER_TURN).planScopeFollows).toBe("week");
  });

  it("gives back the same filter when there is nothing to move", () => {
    expect(followCurrent(LAST_WEEK, BEFORE_TURN)).toBe(LAST_WEEK);
    const fixed: FilterState = { ...DEFAULT_FILTER, planScope: { kind: "week", date: "2026-12-13" } };
    expect(followCurrent(fixed, AFTER_TURN)).toBe(fixed);
  });
});

describe("msToDayTurn", () => {
  it("counts to the next 02:00", () => {
    expect(msToDayTurn(BEFORE_TURN)).toBe(60_000);
    expect(msToDayTurn(AFTER_TURN)).toBe(24 * 60 * 60_000);
  });
});
