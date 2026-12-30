import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import RowContextMenu from "./RowContextMenu";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}));

describe("RowContextMenu", () => {
  it("offers Edit on a row that takes no archive, and closes after it", () => {
    const onEdit = vi.fn();
    const onClose = vi.fn();
    render(<RowContextMenu x={1} y={2} archive={null} onArchive={vi.fn()} onEdit={onEdit} onDelete={vi.fn()} onClose={onClose} />);
    expect(screen.queryByRole("menuitem", { name: "archive" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("menuitem", { name: "edit" }));
    expect(onEdit).toHaveBeenCalledTimes(1);
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("offers the archive beside Edit where the row takes one", () => {
    const onArchive = vi.fn();
    render(<RowContextMenu x={1} y={2} archive="unarchive" onArchive={onArchive} onEdit={vi.fn()} onDelete={vi.fn()} onClose={vi.fn()} />);
    fireEvent.click(screen.getByRole("menuitem", { name: "unarchive" }));
    expect(onArchive).toHaveBeenCalledTimes(1);
  });

  it("offers Delete last, set apart, and closes after it", () => {
    const onDelete = vi.fn();
    const onClose = vi.fn();
    render(<RowContextMenu x={1} y={2} archive="archive" onArchive={vi.fn()} onEdit={vi.fn()} onDelete={onDelete} onClose={onClose} />);
    const items = screen.getAllByRole("menuitem");
    expect(items.map((item) => item.textContent)).toEqual(["edit", "archive", "delete"]);
    expect(items[2]?.previousElementSibling).toHaveAttribute("role", "separator");
    fireEvent.click(screen.getByRole("menuitem", { name: "delete" }));
    expect(onDelete).toHaveBeenCalledTimes(1);
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});
