import { describe, expect, it } from "vitest";
import { withItem } from "./board-overlay";
import type { BoardItem } from "@/api/board";

const at = { epoch: "run", revision: 4 };

const moved: BoardItem = { epoch: "run", revision: 5, items: [{ id: "a", fields: { parent_id: "b" } }] };

describe("withItem", () => {
  it("takes off what a refused write was shown to do", () => {
    const shown = withItem(new Map(), moved, at);
    expect(withItem(shown, { ...moved, withdrawn: true }, at).size).toBe(0);
  });

  it("keeps what a later write painted over the same node", () => {
    const later = withItem(withItem(new Map(), moved, at), { ...moved, revision: 6 }, at);
    expect(withItem(later, { ...moved, withdrawn: true }, at)).toBe(later);
  });
});
