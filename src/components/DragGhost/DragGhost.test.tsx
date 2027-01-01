import { describe, it, expect } from "vitest";
import { render, screen } from "@testing-library/react";
import DragGhost from "./DragGhost";
import type { MindmapNode } from "@/utils/tree-layout";

const NODE: MindmapNode = { id: "task-1", kind: "task", title: "Task", position: 0, tagIds: [], children: [] };

describe("DragGhost", () => {
  it("counts the nodes it carries from two up", () => {
    render(<DragGhost node={NODE} depth={1} count={3} x={0} y={0} />);
    expect(screen.getByTestId("drag-count")).toHaveTextContent("3");
  });

  it("shows no count for one node", () => {
    render(<DragGhost node={NODE} depth={1} count={1} x={0} y={0} />);
    expect(screen.queryByTestId("drag-count")).toBeNull();
  });
});
