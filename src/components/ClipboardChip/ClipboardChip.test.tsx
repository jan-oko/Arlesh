import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import ClipboardChip from "./ClipboardChip";
import { useMindmapData } from "@/components/MindmapView/use-mindmap-data";
import { useClipboardStore } from "@/stores/use-clipboard-store";
import { useInputCaptureStore } from "@/stores/use-input-capture-store";
import { useMindmapStore } from "@/stores/use-mindmap-store";
import { reloadTabs } from "@/stores/use-tabs-store";
import { useViewStore, ALL_VIEWS } from "@/stores/use-view-store";
import type { MindmapNode } from "@/utils/tree-layout";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, options?: { count?: number }) =>
      options?.count === undefined ? key : `${key}:${options.count}`,
  }),
}));
vi.mock("@/components/MindmapView/use-mindmap-data");

function node(id: string, title: string, children: MindmapNode[] = []): MindmapNode {
  return { id, kind: "task", title, position: 0, tagIds: [], children };
}

/** Puts `children` on the board the chip reads. */
function board(children: MindmapNode[], isLoading = false): void {
  vi.mocked(useMindmapData).mockReturnValue({
    tree: node("root", "root", children), isLoading,
  } as unknown as ReturnType<typeof useMindmapData>);
}

const paint = node("paint", "Buy paint", [node("colour", "Pick a colour")]);
const tap = node("tap", "Fix the tap");

function cut(...nodeIds: string[]): void {
  useClipboardStore.setState({ clipboard: { operation: "cut", nodeIds } });
}

const chip = () => screen.queryByRole("button", { name: /clipboardChip\.cut\.count/ });

beforeEach(() => {
  localStorage.clear();
  reloadTabs();
  useClipboardStore.setState({ clipboard: null });
  board([paint, tap]);
});

describe("the clipboard chip", () => {
  it("is drawn for an empty clipboard by nothing", () => {
    const { container } = render(<ClipboardChip />);
    expect(container).toBeEmptyDOMElement();
  });

  it("is the copy's chip for a copy: its glyph, its count, its popover and its ×", () => {
    useClipboardStore.setState({ clipboard: { operation: "copy", nodeIds: ["colour", "paint", "tap"] } });
    const { container } = render(<ClipboardChip />);
    const open = screen.getByRole("button", { name: "clipboardChip.copy.count:2" });
    expect(container.querySelector("svg")).toHaveAttribute("data-glyph", "copy");
    fireEvent.click(open);
    fireEvent.click(screen.getByRole("menuitem", { name: "Fix the tap" }));
    expect(useClipboardStore.getState().clipboard?.operation).toBe("copy");
    fireEvent.click(open);
    fireEvent.click(screen.getByRole("menuitem", { name: "clipboardChip.copy.cancel" }));
    expect(useClipboardStore.getState().clipboard).toBeNull();
  });

  it("drops a deleted node from a copy", () => {
    useClipboardStore.setState({ clipboard: { operation: "copy", nodeIds: ["tap", "gone"] } });
    render(<ClipboardChip />);
    expect(useClipboardStore.getState().clipboard?.nodeIds).toEqual(["tap"]);
  });

  it.each(ALL_VIEWS)("counts the cut nodes, not what is beneath them, in the %s view", (view) => {
    useViewStore.getState().setView(view);
    cut("colour", "paint", "tap");
    render(<ClipboardChip />);
    expect(chip()).toHaveAccessibleName("clipboardChip.cut.count:2");
  });

  it("cancels the cut from its ×", () => {
    cut("tap");
    render(<ClipboardChip />);
    fireEvent.click(screen.getByRole("button", { name: "clipboardChip.cut.cancel" }));
    expect(useClipboardStore.getState().clipboard).toBeNull();
  });

  it("names the cut nodes in its popover, which Escape closes without ending the cut", () => {
    cut("tap", "paint");
    render(<ClipboardChip />);
    const open = screen.getByRole("button", { name: "clipboardChip.cut.count:2" });
    // A real click focuses the button; `fireEvent.click` does not.
    open.focus();
    fireEvent.click(open);
    expect(screen.getByRole("menuitem", { name: "Buy paint" })).toHaveFocus();
    expect(screen.getByRole("menuitem", { name: "Fix the tap" })).toBeInTheDocument();
    expect(useInputCaptureStore.getState().captors.size).toBe(1);

    fireEvent.keyDown(window, { key: "Escape", code: "Escape" });

    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(useClipboardStore.getState().clipboard).not.toBeNull();
    expect(chip()).toHaveFocus();
  });

  it("closes its popover on a press outside, and on a second click", () => {
    cut("tap");
    render(<ClipboardChip />);
    const open = screen.getByRole("button", { name: "clipboardChip.cut.count:1" });
    fireEvent.click(open);
    fireEvent.mouseDown(document.body);
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    fireEvent.click(open);
    fireEvent.mouseDown(open);
    fireEvent.click(open);
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  });

  it("asks the Mindmap to show the node a name is clicked for, and keeps the cut", () => {
    useViewStore.getState().setView("mindmap");
    cut("tap");
    render(<ClipboardChip />);
    fireEvent.click(screen.getByRole("button", { name: "clipboardChip.cut.count:1" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "Fix the tap" }));
    expect(useMindmapStore.getState().requestedReveal).toBe("tap");
    expect(useClipboardStore.getState().clipboard).not.toBeNull();
  });

  it("enters the node from another view, as the node search does", () => {
    useViewStore.getState().setView("list");
    cut("tap");
    render(<ClipboardChip />);
    fireEvent.click(screen.getByRole("button", { name: "clipboardChip.cut.count:1" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "Fix the tap" }));
    expect(useMindmapStore.getState().subtreeRootId).toBe("tap");
  });

  it("drops a deleted node from the cut, and ends a cut left with none", () => {
    cut("tap", "paint");
    const { rerender } = render(<ClipboardChip />);
    board([paint]);
    rerender(<ClipboardChip />);
    expect(useClipboardStore.getState().clipboard?.nodeIds).toEqual(["paint"]);
    board([node("other", "Other")]);
    rerender(<ClipboardChip />);
    expect(useClipboardStore.getState().clipboard).toBeNull();
  });

  it("keeps the cut while the board is still loading", () => {
    board([], true);
    cut("tap");
    render(<ClipboardChip />);
    expect(useClipboardStore.getState().clipboard?.nodeIds).toEqual(["tap"]);
  });
});
