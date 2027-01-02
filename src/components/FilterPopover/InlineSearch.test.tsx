import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import InlineSearch from "./InlineSearch";
import type { FilterDimensions } from "@/hooks/use-filter-dimensions";
import type { FilterEntries } from "@/hooks/use-filter-entries";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}));

const OPTIONS = [
  { value: "1", label: "work", color: null, path: "", detail: null },
  { value: "2", label: "workshop", color: null, path: "", detail: null },
  { value: "3", label: "homework", color: null, path: "", detail: null },
];

const CATALOGUE: FilterDimensions = {
  rowLabel: () => "", groupLabel: () => "", aliases: () => [],
  options: () => OPTIONS,
  valueLabel: (_dimension, value) => value,
  valueColor: () => null,
};

function open() {
  const add = vi.fn();
  const entries: FilterEntries = { entries: () => [], add, cycle: vi.fn(), remove: vi.fn() };
  render(<InlineSearch dimension="tag" catalogue={CATALOGUE} entries={entries} label="Tags" />);
  const box = screen.getByRole("combobox");
  fireEvent.focus(box);
  fireEvent.change(box, { target: { value: "work" } });
  const row = (name: string) => screen.getByRole("option", { name });
  return { add, box, row };
}

describe("InlineSearch — the mouse and the keyboard's highlight", () => {
  it("keeps the first match highlighted while another is hovered, and Enter takes it", () => {
    const { add, box, row } = open();
    fireEvent.mouseEnter(row("homework"));
    expect(row("work")).toHaveAttribute("aria-selected", "true");
    expect(row("homework")).toHaveAttribute("aria-selected", "false");
    expect(box).toHaveAttribute("aria-activedescendant", row("work").id);
    fireEvent.keyDown(box, { key: "Enter" });
    expect(add).toHaveBeenCalledWith("tag", "1", "all");
  });

  it("moves with the arrows from the keyboard's highlight, whatever is hovered", () => {
    const { add, box, row } = open();
    fireEvent.mouseEnter(row("homework"));
    fireEvent.keyDown(box, { key: "ArrowDown" });
    fireEvent.keyDown(box, { key: "Enter" });
    expect(add).toHaveBeenCalledWith("tag", "2", "all");
  });

  it("adds the option clicked", () => {
    const { add, row } = open();
    fireEvent.click(row("homework"));
    expect(add).toHaveBeenCalledWith("tag", "3", "all");
  });
});
