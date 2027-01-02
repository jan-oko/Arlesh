import { describe, it, expect } from "vitest";
import { neighbours } from "@/utils/neighbours";

describe("neighbours", () => {
  const ids = ["a", "b", "c", "d"];

  it("names only the row below a drop at the top, and only the one above at the bottom", () => {
    expect(neighbours(ids, 2, 0)).toEqual({ before: "a" });
    expect(neighbours(ids, 0, 3)).toEqual({ after: "d" });
  });

  it("names both rows around a drop in the middle, without the moved one", () => {
    expect(neighbours(ids, 0, 1)).toEqual({ after: "b", before: "c" });
    expect(neighbours(ids, 3, 1)).toEqual({ after: "a", before: "b" });
  });
});
