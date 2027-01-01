import { describe, it, expect } from "vitest";
import { render, renderHook, act } from "@testing-library/react";
import { usePanZoom, type PanZoomResult } from "./use-pan-zoom";
import { createTabStores, type TabStores } from "@/stores/tab-stores";
import { TabStoresContext } from "@/stores/tab-stores-context";

function makeRef(): React.RefObject<SVGSVGElement | null> {
  return { current: null };
}

describe("usePanZoom — panBy", () => {
  it("moves the transform by the given screen-pixel offset", () => {
    const ref = makeRef();
    const { result } = renderHook(() => usePanZoom(ref));
    const before = result.current.getViewport();

    act(() => result.current.panBy(50, -30));

    const after = result.current.getViewport();
    expect(after.x).toBe(before.x + 50);
    expect(after.y).toBe(before.y - 30);
    expect(after.scale).toBe(before.scale);
  });

  it("accumulates across repeated calls", () => {
    const ref = makeRef();
    const { result } = renderHook(() => usePanZoom(ref));
    const before = result.current.getViewport();

    act(() => {
      result.current.panBy(10, 10);
      result.current.panBy(10, 10);
    });

    const after = result.current.getViewport();
    expect(after.x).toBe(before.x + 20);
    expect(after.y).toBe(before.y + 20);
  });
});

/**
 * Pan and zoom belong to the tab, not to the canvas — and the canvas stays mounted across a tab
 * switch, so the hook has to hand the viewport over: save to the tab being left, restore the tab
 * being arrived at.
 */
describe("usePanZoom across a tab switch", () => {
  it("restores the tab it is given rather than re-centring", () => {
    const stores = createTabStores();
    stores.panZoom.getState().setTransform({ x: 400, y: 120, scale: 1.5 });

    const { result } = renderHook(() => usePanZoom(makeRef()), {
      wrapper: ({ children }) => <TabStoresContext.Provider value={stores}>{children}</TabStoresContext.Provider>,
    });

    expect(result.current.getViewport()).toMatchObject({ x: 400, y: 120, scale: 1.5 });
  });

  it("writes the viewport back to the tab it is leaving, and picks up the one it arrives at", () => {
    const a = createTabStores();
    const b = createTabStores();
    b.panZoom.getState().setTransform({ x: 900, y: 900, scale: 3 });

    const probe: { live: PanZoomResult | null } = { live: null };
    function Probe() {
      probe.live = usePanZoom(makeRef());
      return null;
    }
    function Canvas({ stores }: { stores: TabStores }) {
      return <TabStoresContext.Provider value={stores}><Probe /></TabStoresContext.Provider>;
    }

    const { rerender } = render(<Canvas stores={a} />);
    const first = probe.live;
    if (first === null) throw new Error("the canvas never mounted");
    act(() => first.panBy(70, -20));
    const left = first.getViewport();

    rerender(<Canvas stores={b} />);

    expect(a.panZoom.getState().transform).toMatchObject({ x: left.x, y: left.y });
    const second = probe.live;
    if (second === null) throw new Error("the canvas never re-rendered");
    expect(second.getViewport()).toMatchObject({ x: 900, y: 900, scale: 3 });
  });
});

describe("usePanZoom — a lost release", () => {
  it("stops panning at the first move with no button held", () => {
    const { result } = renderHook(() => usePanZoom(makeRef()));
    const before = result.current.getViewport();
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    const press = { target: svg, currentTarget: svg, button: 0, clientX: 0, clientY: 0, preventDefault: () => {} };
    act(() => result.current.onMouseDown(press as unknown as React.MouseEvent<SVGSVGElement>));
    const move = (x: number, buttons: number) =>
      act(() => { window.dispatchEvent(new MouseEvent("mousemove", { clientX: x, clientY: 0, buttons })); });

    move(10, 1);
    move(20, 0);
    move(90, 1);

    expect(result.current.getViewport().x).toBe(before.x + 10);
  });
});

describe("usePanZoom — userMoves", () => {
  it("counts the user's pans and zooms, and not the automatic centring", () => {
    const { result } = renderHook(() => usePanZoom(makeRef()));

    act(() => { result.current.centerOnPoint(10, 10); result.current.ensureVisible(9000, 9000); });
    expect(result.current.userMoves()).toBe(0);

    act(() => { result.current.panBy(1, 1); result.current.zoomIn(); result.current.zoomOut(); });
    expect(result.current.userMoves()).toBe(3);
  });
});
