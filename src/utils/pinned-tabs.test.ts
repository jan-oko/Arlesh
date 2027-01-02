import { describe, expect, it } from "vitest";
import { canMove, groupOf, insertionIndex, pinnedFirst } from "./pinned-tabs";

const tab = (id: string, pinned = false) => ({ id, pinned });
const strip = [tab("a", true), tab("b", true), tab("c"), tab("d")];
const ids = (tabs: ReadonlyArray<{ id: string }>) => tabs.map((t) => t.id);

describe("pinnedFirst", () => {
  it("puts the pinned tabs first and keeps each group in its order", () => {
    const mixed = [tab("c"), tab("a", true), tab("d"), tab("b", true)];
    expect(ids(pinnedFirst(mixed))).toEqual(["a", "b", "c", "d"]);
    expect(ids(mixed)).toEqual(["c", "a", "d", "b"]);
  });
});

describe("where a tab goes as it arrives", () => {
  it("opens after the open tab", () => {
    expect(insertionIndex(strip, "c", false)).toBe(3);
  });

  it.each(["a", "b"])("never opens inside the pinned group (open tab %s)", (active) => {
    expect(insertionIndex(strip, active, false)).toBe(2);
  });

  it.each(["a", "d"])("takes a pinned tab last of the pinned ones (open tab %s)", (active) => {
    expect(insertionIndex(strip, active, true)).toBe(2);
  });
});

describe("groupOf", () => {
  it("bounds a pinned tab to the pinned places and any other to the rest", () => {
    expect(groupOf(strip, 1)).toEqual({ first: 0, last: 1 });
    expect(groupOf(strip, 2)).toEqual({ first: 2, last: 3 });
    expect(groupOf([tab("a")], 0)).toEqual({ first: 0, last: 0 });
  });
});

describe("canMove", () => {
  it("moves a tab within its own group", () => {
    expect(canMove(strip, 0, 1)).toBe(true);
    expect(canMove(strip, 3, 2)).toBe(true);
  });

  it("moves nothing across the boundary", () => {
    expect(canMove(strip, 1, 2)).toBe(false);
    expect(canMove(strip, 2, 0)).toBe(false);
  });

  it("moves nothing off the strip, or to where it already is", () => {
    expect(canMove(strip, 0, 0)).toBe(false);
    expect(canMove(strip, 3, 4)).toBe(false);
    expect(canMove(strip, -1, 0)).toBe(false);
  });
});
