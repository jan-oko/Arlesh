import { describe, it, expect, vi } from "vitest";
import { renderHook, act } from "@testing-library/react";
import { useCentreOnLanding, type Landing } from "./use-centre-on-landing";
import type { MindmapNode, Position } from "@/utils/tree-layout";

function node(id: string, position: number, children: MindmapNode[] = []): MindmapNode {
  return { id, kind: "domain", title: id, position, tagIds: [], children };
}

const BEFORE = node("root", 0, [node("a", 0), node("b", 1), node("target", 2)]);
const AFTER = node("root", 0, [node("target", 2, [node("a", 0), node("b", 1)])]);
const DROP = { ids: ["a", "b"], targetId: "target", position: 0, count: 2 };
/** A pasted copy: the window knows where its nodes land, not their ids. */
const COPY = { targetId: "target", position: 0, count: 2 };

function at(x: number): Map<string, Position> {
  return new Map([["target", { x, y: 7, depth: 1 }]]);
}

interface Props {
  landed: Landing | null;
  tree: MindmapNode;
  positions: Map<string, Position>;
  isDragging: boolean;
}

function setup() {
  const canvas = { centerOnPoint: vi.fn(), userMoves: vi.fn().mockReturnValue(0) };
  const canvasRef = { current: canvas };
  const initialProps: Props = { landed: null, tree: BEFORE, positions: at(100), isDragging: false };
  const view = renderHook((props: Props) => useCentreOnLanding({ ...props, canvasRef, tabId: "tab" }), { initialProps });
  let props = initialProps;
  const rerender = (changed: Partial<Props>) => { props = { ...props, ...changed }; view.rerender(props); };
  let answer: (moved: boolean) => void = () => {};
  const land = (what: Omit<Landing, "moved">) =>
    rerender({ landed: { ...what, moved: new Promise<boolean>((resolve) => { answer = resolve; }) } });
  const drop = () => land(DROP);
  const draw = (tree: MindmapNode, x: number, isDragging = false) => rerender({ tree, positions: at(x), isDragging });
  const settle = (moved: boolean) => act(async () => { answer(moved); });
  return { canvas, isPending: () => view.result.current(), land, drop, draw, settle };
}

describe("useCentreOnLanding", () => {
  it("centres on the target of a pasted copy once as many new nodes are drawn where they land", async () => {
    const { canvas, land, draw, settle } = setup();

    land(COPY);
    draw(node("root", 0, [node("target", 2, [node("new", 0)])]), 100);
    expect(canvas.centerOnPoint).not.toHaveBeenCalled();
    draw(node("root", 0, [node("target", 2, [node("new", 0), node("other", 1)])]), 40);
    await settle(true);
    draw({ ...AFTER }, 90);

    expect(canvas.centerOnPoint.mock.calls).toEqual([[40, 7]]);
  });

  it("centres on the target once the moved board is drawn, and only once", async () => {
    const { canvas, drop, draw, settle, isPending } = setup();

    drop();
    draw(BEFORE, 100);
    expect(canvas.centerOnPoint).not.toHaveBeenCalled();
    expect(isPending()).toBe(true);
    draw(AFTER, 40);
    draw({ ...AFTER }, 40);
    await settle(true);
    draw({ ...AFTER }, 90);

    expect(canvas.centerOnPoint.mock.calls).toEqual([[40, 7]]);
    expect(isPending()).toBe(false);
  });

  it("follows the target if it moves again before the write is answered", async () => {
    const { canvas, drop, draw } = setup();

    drop();
    draw(AFTER, 40);
    draw({ ...AFTER }, 55);

    expect(canvas.centerOnPoint.mock.calls).toEqual([[40, 7], [55, 7]]);
  });

  it("centres when the write is answered if the board never showed the move as expected", async () => {
    const { canvas, drop, settle } = setup();

    drop();
    await settle(true);

    expect(canvas.centerOnPoint.mock.calls).toEqual([[100, 7]]);
  });

  it("moves nothing for a cancelled or refused drop", async () => {
    const { canvas, drop, draw, settle } = setup();

    drop();
    await settle(false);
    draw(AFTER, 40);

    expect(canvas.centerOnPoint).not.toHaveBeenCalled();
  });

  it("leaves the canvas alone once the user has panned or zoomed", async () => {
    const { canvas, drop, draw, settle } = setup();

    drop();
    canvas.userMoves.mockReturnValue(1);
    draw(AFTER, 40);
    await settle(true);

    expect(canvas.centerOnPoint).not.toHaveBeenCalled();
  });

  it("gives way to a drag started before the board arrives", () => {
    const { canvas, drop, draw } = setup();

    drop();
    draw(BEFORE, 100, true);
    draw(AFTER, 40);

    expect(canvas.centerOnPoint).not.toHaveBeenCalled();
  });
});
