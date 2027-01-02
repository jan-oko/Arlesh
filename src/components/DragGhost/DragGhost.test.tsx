import { describe, it, expect } from "vitest";
import { render, screen } from "@testing-library/react";
import { createStore } from "zustand/vanilla";
import DragGhost from "./DragGhost";
import type { MindmapNode } from "@/utils/tree-layout";

const NODE: MindmapNode = { id: "task-1", kind: "task", title: "Task", position: 0, tagIds: [], children: [] };

const AT = createStore(() => ({ at: { x: 0, y: 0 } }));

describe("DragGhost", () => {
  it("counts the nodes it carries from two up", () => {
    render(<DragGhost node={NODE} depth={1} count={3} position={AT} />);
    expect(screen.getByTestId("drag-count")).toHaveTextContent("3");
  });

  it("draws the count inside its own box, which is what WebKitGTK clips to", () => {
    render(<DragGhost node={NODE} depth={1} count={12} position={AT} />);
    const badge = screen.getByTestId("drag-count");
    const svg = badge.closest("svg");
    const shift = (element: Element | null) =>
      Number(/translate\((-?[\d.]+)/.exec(element?.getAttribute("transform") ?? "")?.[1]);
    const rect = badge.querySelector("rect");
    const left = shift(badge.parentElement) + shift(badge) + Number(rect?.getAttribute("x"));
    expect(left).toBeGreaterThan(0);
    expect(left + Number(rect?.getAttribute("width"))).toBeLessThan(Number(svg?.getAttribute("width")));
  });

  it("shows no count for one node", () => {
    render(<DragGhost node={NODE} depth={1} count={1} position={AT} />);
    expect(screen.queryByTestId("drag-count")).toBeNull();
  });

  it.each([true, false])("draws a Flow item's little icon by whether its Flow is a Habit (%s)", (isHabit) => {
    const item: MindmapNode = {
      ...NODE, id: "flow-task-1", kind: "flow_task",
      flowItem: { itemType: "flow_task", flowId: "5", isHabit, flowScopeN: null, flowScopeKind: null, cycles: [], dependsOn: [], template: {} },
    };
    render(<DragGhost node={item} depth={1} count={1} position={AT} />);
    const mark = document.querySelector("[data-flow-mark]");
    expect(mark?.getAttribute("data-flow-mark")).toBe(isHabit ? "habit" : "flow");
  });
});
