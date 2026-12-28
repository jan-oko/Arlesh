import { describe, it, expect } from "vitest";
import { isNewer, unfinishedNodes } from "@/utils/board-pending";
import type { PendingNodes } from "@/api/board";

const told = (version: number, epoch = "run1"): PendingNodes => ({
  epoch, version, nodes: [{ id: "queued" }, { id: "finishing", until: 5 }],
});

describe("the nodes a window marks", () => {
  it("are those queued, and those whose outcome its board does not hold", () => {
    expect([...unfinishedNodes(told(1), { epoch: "run1", revision: 4 })]).toEqual(["queued", "finishing"]);
    expect([...unfinishedNodes(told(1), { epoch: "run1", revision: 5 })]).toEqual(["queued"]);
  });

  it("are none for another run of the producer, or with no board", () => {
    expect(unfinishedNodes(told(1), { epoch: "run2", revision: 1 }).size).toBe(0);
    expect(unfinishedNodes(told(1), null).size).toBe(0);
    expect(unfinishedNodes(null, { epoch: "run1", revision: 1 }).size).toBe(0);
  });

  it("never go back to an older telling", () => {
    expect(isNewer(told(2), told(1))).toBe(false);
    expect(isNewer(told(2), told(3))).toBe(true);
    expect(isNewer(told(2), told(1, "run2"))).toBe(true);
    expect(isNewer(null, told(1))).toBe(true);
  });
});
