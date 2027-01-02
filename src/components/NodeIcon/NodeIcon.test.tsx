import { describe, it, expect } from "vitest";
import { render } from "@testing-library/react";
import NodeIcon from "./NodeIcon";
import NodeGlyph from "./NodeGlyph";
import { getNodeSize } from "@/utils/node-meta";
import type { NodeKind } from "@/utils/tree-layout";

const ITEM_KINDS = ["flow_task", "flow_goal", "flow_commitment", "flow_expectation"] as const;

function draw(kind: NodeKind, { isHabit = false, r = 10 } = {}) {
  return render(
    <svg>
      <NodeIcon kind={kind} status="todo" isBlocked={false} isHabit={isHabit} cx={50} cy={50} r={r} color="red" opacity={1} />
    </svg>,
  ).container;
}

const translateY = (element: Element | null) =>
  Number(/translate\(0 (-?[\d.]+)\)/.exec(element?.getAttribute("transform") ?? "")?.[1]);

describe("NodeIcon in a Flow", () => {
  it.each(ITEM_KINDS)("draws the Flow icon above a %s's own, which keeps its size", (kind) => {
    const item = draw(kind);
    const mark = item.querySelector("[data-flow-mark='flow']");
    const own = item.querySelector("[data-flow-own-icon]");
    expect(mark?.querySelectorAll("path")).toHaveLength(2);
    expect(translateY(mark)).toBeLessThan(0);
    expect(translateY(own)).toBeGreaterThan(0);
    const ordinary = draw(kind.replace("flow_", "") as NodeKind);
    expect(own?.innerHTML).toBe(ordinary.querySelector("svg")?.innerHTML);
  });

  it("draws the Habit icon when the item's Flow is a Habit", () => {
    const item = draw("flow_task", { isHabit: true });
    expect(item.querySelector("[data-flow-mark='habit']")).not.toBeNull();
    expect(item.querySelector("[data-flow-mark='flow']")).toBeNull();
  });

  it.each(["flow", "task", "goal", "commitment", "expectation"] as const)("leaves a %s alone", (kind) => {
    expect(draw(kind, { isHabit: true }).querySelector("[data-flow-mark]")).toBeNull();
  });

  it.each([[5, 1.4], [6, 1], [10, 1]])("at r=%s draws the waves %s times their usual weight", (r, weight) => {
    const stroke = draw("flow_task", { r }).querySelector("[data-flow-mark] g")?.getAttribute("stroke-width");
    expect(Number(stroke)).toBeCloseTo(r * 0.8 * 0.2 * weight, 5);
  });

  it.each([0, 1, 2, 3, 4])("fits inside the node at depth %s without making it taller", (depth) => {
    const { height, iconWidth } = getNodeSize(depth);
    const r = (iconWidth - 8) / 2;
    const item = draw("flow_task", { r });
    const markTop = translateY(item.querySelector("[data-flow-mark]")) - r * 0.8;
    const ownBottom = translateY(item.querySelector("[data-flow-own-icon]")) + r;
    expect(ownBottom - markTop).toBeLessThanOrEqual(height);
    expect(markTop + ownBottom).toBeCloseTo(0, 5);
  });
});

describe("NodeGlyph", () => {
  const glyph = (kind: NodeKind) =>
    render(<NodeGlyph kind={kind} status="todo" isBlocked={false} isHabit={false} halfSize={10} color="red" />)
      .container.querySelector("svg")!;

  it("is a square for an ordinary node", () => {
    const svg = glyph("task");
    expect(svg.getAttribute("width")).toBe("20");
    expect(svg.getAttribute("height")).toBe("20");
  });

  it("is as tall as a Flow item's pair needs, and no wider", () => {
    const svg = glyph("flow_task");
    expect(svg.getAttribute("width")).toBe("20");
    expect(Number(svg.getAttribute("height"))).toBeGreaterThanOrEqual(9 * 3.6);
  });
});
