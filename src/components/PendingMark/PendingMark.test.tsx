import { describe, it, expect, beforeEach, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { useBoardStore } from "@/stores/use-board-store";
import { storedRowId } from "@/test/stored-id";
import PendingMark from "./PendingMark";

vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string) => key }) }));

const MINE = storedRowId(1);
const OTHER = storedRowId(2);

const mark = (...ids: string[]): void => useBoardStore.setState({ unfinished: new Set(ids) });
const marks = (): HTMLElement[] => screen.queryAllByRole("img", { name: "pendingChange" });

describe("PendingMark", () => {
  beforeEach(() => mark());

  it("is drawn only while its own node is unfinished", () => {
    render(<><PendingMark rowId={MINE} /><PendingMark rowId={undefined} /></>);
    expect(marks()).toHaveLength(0);

    act(() => mark(OTHER));
    expect(marks()).toHaveLength(0);

    act(() => mark(MINE, OTHER));
    expect(marks()).toHaveLength(1);

    act(() => mark());
    expect(marks()).toHaveLength(0);
  });

  it("is a circle inside an SVG node", () => {
    mark(MINE);
    render(<svg><PendingMark rowId={MINE} at={{ x: 10, y: 0 }} /></svg>);

    expect(marks()[0]?.querySelector("circle")?.getAttribute("cx")).toBe("10");
  });
});
