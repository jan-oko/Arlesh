import { describe, it, expect, vi } from "vitest";
import { fireEvent, render } from "@testing-library/react";
import MindmapNode from "./MindmapNode";
import type { MindmapNode as MindmapNodeData } from "@/utils/tree-layout";
import { storedRowId } from "@/test/stored-id";

vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string) => key }) }));
vi.mock("@/hooks/use-tag-names", () => ({ useTagNames: () => new Map() }));
vi.mock("@/hooks/use-scope-range-label", () => ({ useScopeRangeLabel: () => null }));

function node(extra: Partial<MindmapNodeData> = {}): MindmapNodeData {
  return { id: "task-1", rowId: storedRowId(1), kind: "task", title: "Late work", status: "todo", position: 0, tagIds: [], children: [], ...extra };
}

function draw(data: MindmapNodeData, isSelected = false, handlers: { onSelect?: (id: string) => void; onStatusClick?: (id: string) => void; mark?: "cut" | "copy" } = {}) {
  return render(
    <svg>
      <MindmapNode
        node={data}
        parentKind={null}
        position={{ x: 0, y: 0, depth: 1 }}
        isSelected={isSelected}
        isFocusExempt={false}
        mark={handlers.mark ?? null}
        isCollapsed={false}
        isDragTarget={false}
        hasClipboard={false}
        isEditing={false}
        onSelect={handlers.onSelect ?? vi.fn()}
        {...(handlers.onStatusClick === undefined ? {} : { onStatusClick: handlers.onStatusClick })}
        onDoubleClick={vi.fn()}
        onCommitEdit={vi.fn()}
        onCancelEdit={vi.fn()}
        onContextAction={vi.fn()}
        onDragStart={vi.fn()}
      />
    </svg>,
  );
}

function outline(container: HTMLElement): string | null {
  return container.querySelector("rect")?.getAttribute("stroke") ?? null;
}

describe("MindmapNode — Overdue", () => {
  it("draws the amber border and says Overdue in its description", () => {
    const { container, getByRole } = draw(node({ overdue: true }));
    expect(outline(container)).toBe("var(--overdue)");
    expect(getByRole("treeitem")).toHaveAccessibleDescription("overdue");
  });

  it("takes the selected-and-Overdue colour when selected", () => {
    const { container } = draw(node({ overdue: true }), true);
    expect(outline(container)).toBe("var(--overdue-selected)");
  });

  it("keeps the plain selection colour on a selected node that is not Overdue", () => {
    const { container, getByRole } = draw(node(), true);
    expect(outline(container)).toBe("var(--node-border-selected)");
    expect(getByRole("treeitem")).not.toHaveAttribute("aria-describedby");
  });
});

describe("MindmapNode — status icon", () => {
  it("selects the node and steps its status on a tap", () => {
    const onSelect = vi.fn();
    const onStatusClick = vi.fn();
    const { container } = draw(node(), false, { onSelect, onStatusClick });
    const hit = container.querySelector("rect[data-gesture-skip]");
    if (hit === null) throw new Error("no status hit area");
    fireEvent.click(hit);
    expect(onSelect).toHaveBeenCalledWith("task-1");
    expect(onStatusClick).toHaveBeenCalledWith("task-1");
  });

  it("selects the node its quick action menu is opened on", () => {
    const onSelect = vi.fn();
    const { getByRole } = draw(node(), false, { onSelect });
    fireEvent.contextMenu(getByRole("treeitem"));
    expect(onSelect).toHaveBeenCalledWith("task-1");
  });
});

describe("MindmapNode — quick action menu and drag", () => {
  it("closes the menu when the node starts to be dragged: a sheet would cover the drop targets", () => {
    const element = (isDragSource: boolean) => (
      <svg>
        <MindmapNode
          node={node()} parentKind={null} position={{ x: 0, y: 0, depth: 1 }} isSelected={false}
          isFocusExempt={false} isCollapsed={false} isDragTarget={false} isDragSource={isDragSource}
          hasClipboard={false} isEditing={false} onSelect={vi.fn()} onDoubleClick={vi.fn()} onCommitEdit={vi.fn()}
          onCancelEdit={vi.fn()} onContextAction={vi.fn()} onDragStart={vi.fn()}
        />
      </svg>
    );
    const { getByRole, queryByText, rerender } = render(element(false));
    fireEvent.contextMenu(getByRole("treeitem"));
    expect(queryByText("edit")).not.toBeNull();
    rerender(element(true));
    expect(queryByText("edit")).toBeNull();
    // And stays closed once the node is put down.
    rerender(element(false));
    expect(queryByText("edit")).toBeNull();
  });
});

describe("MindmapNode — cut", () => {
  const dashes = (container: HTMLElement) => container.querySelector("rect")?.getAttribute("stroke-dasharray") ?? null;

  it("is faded with a dashed outline", () => {
    const { container, getByRole } = draw(node(), false, { mark: "cut" });
    expect(dashes(container)).toBe("5 4");
    expect(outline(container)).toBe("var(--node-text)");
    expect(getByRole("treeitem").style.opacity).toBe("0.45");
  });

  it("keeps the selection and Overdue colours, dashed", () => {
    const selected = draw(node(), true, { mark: "cut" });
    expect(outline(selected.container)).toBe("var(--node-border-selected)");
    expect(dashes(selected.container)).toBe("5 4");
    selected.unmount();
    const overdue = draw(node({ overdue: true }), false, { mark: "cut" });
    expect(outline(overdue.container)).toBe("var(--overdue)");
    expect(dashes(overdue.container)).toBe("5 4");
  });

  it("is not faded twice when it is archived too", () => {
    const { getByRole } = draw(node({ archived: true }), false, { mark: "cut" });
    expect(getByRole("treeitem").style.opacity).toBe("0.45");
  });

  it("has a solid outline when it is neither cut nor copied", () => {
    expect(dashes(draw(node()).container)).toBeNull();
  });
});

describe("MindmapNode — copied", () => {
  it("has the dashed outline and keeps its full colours", () => {
    const plain = draw(node());
    const opacity = plain.getByRole("treeitem").style.opacity;
    plain.unmount();
    const { container, getByRole } = draw(node(), false, { mark: "copy" });
    expect(container.querySelector("rect")?.getAttribute("stroke-dasharray")).toBe("5 4");
    expect(getByRole("treeitem").style.opacity).toBe(opacity);
  });

  it("keeps the selection colour, dashed", () => {
    const { container } = draw(node(), true, { mark: "copy" });
    expect(outline(container)).toBe("var(--node-border-selected)");
  });
});
