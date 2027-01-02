import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import NodeSearchModal from "./NodeSearchModal";
import type { SearchableNode } from "@/utils/mindmap-tree";
import { dismissTopSheet } from "@/utils/dismiss-sheet";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key, i18n: { dir: () => "ltr" } }),
}));

const NODES: SearchableNode[] = [
  { id: "goal-1", title: "Ship MVP", kind: "goal", path: ["Work"] },
  { id: "task-2", title: "Write docs", kind: "task", path: ["Ship MVP", "Work"] },
  { id: "task-3", title: "Ship the newsletter", kind: "task", path: ["Marketing"] },
];

beforeEach(() => { vi.clearAllMocks(); });

describe("NodeSearchModal", () => {

  describe("ways out (the phone has no Escape key)", () => {
    it("closes on the close button", () => {
      const onClose = vi.fn();
      render(<NodeSearchModal nodes={NODES} onSelect={vi.fn()} onClose={onClose} />);
      fireEvent.click(screen.getByRole("button", { name: "sheetClose" }));
      expect(onClose).toHaveBeenCalledTimes(1);
    });

    it("closes on a tap outside the panel, and not on a tap inside it", () => {
      const onClose = vi.fn();
      const { container } = render(<NodeSearchModal nodes={NODES} onSelect={vi.fn()} onClose={onClose} />);
      fireEvent.click(screen.getByRole("dialog"));
      expect(onClose).not.toHaveBeenCalled();
      const overlay = container.firstElementChild;
      if (overlay === null) throw new Error("no overlay");
      fireEvent.click(overlay);
      expect(onClose).toHaveBeenCalledTimes(1);
    });

    it("closes once on Android's back, which Escapes the top dialog", () => {
      const onClose = vi.fn();
      render(<NodeSearchModal nodes={NODES} onSelect={vi.fn()} onClose={onClose} />);
      expect(dismissTopSheet()).toBe(true);
      expect(onClose).toHaveBeenCalledTimes(1);
    });
  });
  it("opens with the search focused", () => {
    render(<NodeSearchModal nodes={NODES} onSelect={vi.fn()} onClose={vi.fn()} />);
    expect(screen.getByRole("textbox")).toHaveFocus();
  });

  it("shows nothing (no results, no empty message) until the user types", () => {
    render(<NodeSearchModal nodes={NODES} onSelect={vi.fn()} onClose={vi.fn()} />);
    expect(screen.queryByRole("listitem")).not.toBeInTheDocument();
    expect(screen.queryByText("common:noResults")).not.toBeInTheDocument();
  });

  it("filters nodes by title (case-insensitive) once typed", () => {
    render(<NodeSearchModal nodes={NODES} onSelect={vi.fn()} onClose={vi.fn()} />);
    fireEvent.change(screen.getByPlaceholderText("common:searchNodesPlaceholder"), { target: { value: "ship" } });
    expect(screen.getByText("Ship MVP")).toBeInTheDocument();
    expect(screen.getByText("Ship the newsletter")).toBeInTheDocument();
    expect(screen.queryByText("Write docs")).not.toBeInTheDocument();
  });

  it("sorts results by kind order (aspect→project→domain→flow→goal→task→info)", () => {
    const mixed: SearchableNode[] = [
      { id: "task-1", title: "match a", kind: "task", path: [] },
      { id: "goal-1", title: "match b", kind: "goal", path: [] },
      { id: "domain-1", title: "match c", kind: "domain", path: [] },
    ];
    render(<NodeSearchModal nodes={mixed} onSelect={vi.fn()} onClose={vi.fn()} />);
    fireEvent.change(screen.getByPlaceholderText("common:searchNodesPlaceholder"), { target: { value: "match" } });
    const items = screen.getAllByRole("listitem").map((li) => li.textContent);
    expect(items[0]).toContain("match c"); // domain first
    expect(items[1]).toContain("match b"); // then goal
    expect(items[2]).toContain("match a"); // then task
  });

  it("disambiguates duplicate titles with the parent path in faded parentheses", () => {
    const dupes: SearchableNode[] = [
      { id: "info-1", title: "Notes", kind: "info", path: ["Ship MVP", "Work"] },
      { id: "info-2", title: "Notes", kind: "info", path: ["Launch", "Marketing"] },
    ];
    render(<NodeSearchModal nodes={dupes} onSelect={vi.fn()} onClose={vi.fn()} />);
    fireEvent.change(screen.getByPlaceholderText("common:searchNodesPlaceholder"), { target: { value: "notes" } });
    // Immediate parent alone distinguishes the two.
    expect(screen.getByText("(Ship MVP)")).toBeInTheDocument();
    expect(screen.getByText("(Launch)")).toBeInTheDocument();
  });

  it("extends the path outward when the immediate parent still collides", () => {
    const dupes: SearchableNode[] = [
      { id: "info-1", title: "Notes", kind: "info", path: ["Plan", "Work"] },
      { id: "info-2", title: "Notes", kind: "info", path: ["Plan", "Home"] },
    ];
    render(<NodeSearchModal nodes={dupes} onSelect={vi.fn()} onClose={vi.fn()} />);
    fireEvent.change(screen.getByPlaceholderText("common:searchNodesPlaceholder"), { target: { value: "notes" } });
    expect(screen.getByText("(Work › Plan)")).toBeInTheDocument();
    expect(screen.getByText("(Home › Plan)")).toBeInTheDocument();
  });

  // The prefix comparison inside disambiguations() joins path segments with "\u0000", written as an
  // escape rather than as a raw byte (a raw one costs the file its git diff). The separator has to be
  // a character no title can contain: joined with a space, "A" + "B C" and "A B" + "C" are the same
  // string, so info-1 would look like it still collided with info-3 and would walk a level further
  // out than it needs to, showing "Q" it did not have to show.
  it("compares path prefixes segment-wise, so titles that run together are not a collision", () => {
    const dupes: SearchableNode[] = [
      { id: "info-1", title: "Notes", kind: "info", path: ["A", "B C", "Q"] },
      { id: "info-2", title: "Notes", kind: "info", path: ["A", "XX", "R"] },
      { id: "info-3", title: "Notes", kind: "info", path: ["A B", "C", "S"] },
    ];
    render(<NodeSearchModal nodes={dupes} onSelect={vi.fn()} onClose={vi.fn()} />);
    fireEvent.change(screen.getByPlaceholderText("common:searchNodesPlaceholder"), { target: { value: "notes" } });
    expect(screen.getByText("(B C › A)")).toBeInTheDocument();
    expect(screen.queryByText("(Q › B C › A)")).not.toBeInTheDocument();
    expect(screen.getByText("(XX › A)")).toBeInTheDocument();
    expect(screen.getByText("(A B)")).toBeInTheDocument();
  });

  it("selects a node on click, passing its id", () => {
    const onSelect = vi.fn();
    render(<NodeSearchModal nodes={NODES} onSelect={onSelect} onClose={vi.fn()} />);
    fireEvent.change(screen.getByPlaceholderText("common:searchNodesPlaceholder"), { target: { value: "docs" } });
    fireEvent.mouseDown(screen.getByText("Write docs"));
    expect(onSelect).toHaveBeenCalledWith("task-2");
  });

  it("selects the active result on Enter, and navigates with arrows", () => {
    const onSelect = vi.fn();
    render(<NodeSearchModal nodes={NODES} onSelect={onSelect} onClose={vi.fn()} />);
    const input = screen.getByPlaceholderText("common:searchNodesPlaceholder");
    fireEvent.change(input, { target: { value: "ship" } }); // two matches: goal then task
    fireEvent.keyDown(input, { key: "ArrowDown" }); // move to the 2nd
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onSelect).toHaveBeenCalledWith("task-3");
  });

  describe("the mouse and the keyboard's highlight", () => {
    const box = () => screen.getByRole("textbox");
    const row = (title: string) => {
      const found = screen.getByText(title).closest("li");
      if (found === null) throw new Error("no row");
      return found;
    };

    it("keeps the first result highlighted while another is hovered, and Enter takes it", () => {
      const onSelect = vi.fn();
      render(<NodeSearchModal nodes={NODES} onSelect={onSelect} onClose={vi.fn()} />);
      fireEvent.change(box(), { target: { value: "ship" } });
      fireEvent.mouseEnter(row("Ship the newsletter"));
      expect(row("Ship MVP").className).toContain("active");
      expect(row("Ship the newsletter").className).not.toContain("active");
      fireEvent.keyDown(box(), { key: "Enter" });
      expect(onSelect).toHaveBeenCalledWith("goal-1");
    });

    it("moves with the arrows from the keyboard's highlight, whatever is hovered", () => {
      const onShowCard = vi.fn();
      render(<NodeSearchModal nodes={NODES} onSelect={vi.fn()} onClose={vi.fn()} onShowCard={onShowCard} />);
      fireEvent.change(box(), { target: { value: "s" } });
      fireEvent.mouseEnter(row("Ship the newsletter"));
      fireEvent.keyDown(box(), { key: "ArrowDown" });
      fireEvent.keyDown(box(), { code: "KeyS", key: "s", altKey: true });
      expect(onShowCard).toHaveBeenCalledWith("task-2");
    });
  });

  it("closes on Escape", () => {
    const onClose = vi.fn();
    render(<NodeSearchModal nodes={NODES} onSelect={vi.fn()} onClose={onClose} />);
    fireEvent.keyDown(screen.getByPlaceholderText("common:searchNodesPlaceholder"), { key: "Escape" });
    expect(onClose).toHaveBeenCalled();
  });

  it("shows a no-results message when a query matches nothing", () => {
    render(<NodeSearchModal nodes={NODES} onSelect={vi.fn()} onClose={vi.fn()} />);
    fireEvent.change(screen.getByPlaceholderText("common:searchNodesPlaceholder"), { target: { value: "zzz" } });
    expect(screen.getByText("common:noResults")).toBeInTheDocument();
  });

  describe("the highlighted row's Alt chords", () => {
    const box = () => screen.getByRole("textbox");
    const typeShip = () => fireEvent.change(box(), { target: { value: "ship" } });
    const altEnter = () => fireEvent.keyDown(box(), { key: "Enter", code: "Enter", altKey: true });
    const altE = () => fireEvent.keyDown(box(), { code: "KeyE", key: "e", altKey: true });
    const altS = () => fireEvent.keyDown(box(), { code: "KeyS", key: "s", altKey: true });

    function open(props: Partial<Parameters<typeof NodeSearchModal>[0]> = {}) {
      const handlers = { onSelect: vi.fn(), onClose: vi.fn(), onCycle: vi.fn(), onEdit: vi.fn(() => true), onShowCard: vi.fn() };
      const view = render(<NodeSearchModal nodes={NODES} {...handlers} {...props} />);
      typeShip();
      return { ...handlers, ...view };
    }

    it("cycles on Alt+Enter, neither selecting nor closing", () => {
      const { onCycle, onSelect, onClose } = open();
      fireEvent.keyDown(box(), { key: "ArrowDown" });
      altEnter();
      expect(onCycle).toHaveBeenCalledWith("task-3");
      expect(onSelect).not.toHaveBeenCalled();
      expect(onClose).not.toHaveBeenCalled();
    });

    it("keeps the acted-on row highlighted when it drops out of the offered nodes", () => {
      const { onCycle, rerender } = open();
      fireEvent.keyDown(box(), { key: "ArrowDown" });
      altEnter();
      rerender(<NodeSearchModal nodes={NODES.filter((n) => n.id !== "task-3")} onSelect={vi.fn()} onClose={vi.fn()} onCycle={onCycle} />);
      altEnter();
      expect(onCycle).toHaveBeenLastCalledWith("task-3");
    });

    it("asks for the editor on Alt+E and stays open", () => {
      const { onEdit, onClose } = open();
      altE();
      expect(onEdit).toHaveBeenCalledWith("goal-1");
      expect(onClose).not.toHaveBeenCalled();
    });

    it("shows the card on Alt+S and stays open", () => {
      const { onShowCard, onClose } = open();
      altS();
      expect(onShowCard).toHaveBeenCalledTimes(1);
      expect(onClose).not.toHaveBeenCalled();
    });

    it("reads the physical key, so a layout that types another character still works", () => {
      const { onShowCard } = open();
      fireEvent.keyDown(box(), { code: "KeyS", key: "ß", altKey: true });
      expect(onShowCard).toHaveBeenCalledTimes(1);
    });

    it("leaves a plain key, and a chord with another modifier held, to the query", () => {
      const { onShowCard, onEdit } = open();
      fireEvent.keyDown(box(), { code: "KeyS", key: "s" });
      fireEvent.keyDown(box(), { code: "KeyS", key: "S", altKey: true, shiftKey: true });
      fireEvent.keyDown(box(), { code: "KeyE", key: "e", altKey: true, ctrlKey: true });
      expect(onShowCard).not.toHaveBeenCalled();
      expect(onEdit).not.toHaveBeenCalled();
    });

    it("does nothing with no results", () => {
      const onShowCard = vi.fn(); const onCycle = vi.fn();
      render(<NodeSearchModal nodes={NODES} onSelect={vi.fn()} onClose={vi.fn()} onShowCard={onShowCard} onCycle={onCycle} />);
      altS(); altEnter();
      expect(onShowCard).not.toHaveBeenCalled();
      expect(onCycle).not.toHaveBeenCalled();
    });
  });
});
