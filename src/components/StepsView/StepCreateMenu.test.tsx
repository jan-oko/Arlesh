import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import StepCreateMenu from "./StepCreateMenu";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}));

function open() {
  const onCreate = vi.fn();
  render(<StepCreateMenu kinds={["task", "goal", "info"]} onCreate={onCreate} />);
  fireEvent.click(screen.getByRole("button", { name: "stepsView:addToStep" }));
  const item = (kind: string) => screen.getByRole("menuitem", { name: new RegExp(`^nodeKinds:${kind}`) });
  return { onCreate, item };
}

describe("StepCreateMenu — the mouse and the keyboard's highlight", () => {
  it("keeps the first kind highlighted while another is hovered, and Enter takes it", () => {
    const { onCreate, item } = open();
    fireEvent.mouseEnter(item("info"));
    expect(item("task").className).toContain("itemHighlighted");
    expect(item("info").className).not.toContain("itemHighlighted");
    fireEvent.keyDown(window, { key: "Enter" });
    expect(onCreate).toHaveBeenCalledWith("task");
  });

  it("moves with the arrows from the keyboard's highlight, whatever is hovered", () => {
    const { onCreate, item } = open();
    fireEvent.mouseEnter(item("info"));
    fireEvent.keyDown(window, { key: "ArrowDown" });
    fireEvent.keyDown(window, { key: "Enter" });
    expect(onCreate).toHaveBeenCalledWith("goal");
  });

  it("creates the kind clicked", () => {
    const { onCreate, item } = open();
    fireEvent.click(item("info"));
    expect(onCreate).toHaveBeenCalledWith("info");
  });
});
