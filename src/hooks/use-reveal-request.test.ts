import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, renderHook } from "@testing-library/react";
import { useRevealRequest } from "./use-reveal-request";
import { useMindmapStore } from "@/stores/use-mindmap-store";
import { reloadTabs } from "@/stores/use-tabs-store";

const ensureVisible = vi.fn();
const canvas = { current: { ensureVisible } };
const positions = new Map([["drawn", { x: 10, y: 20, depth: 1 }]]);

beforeEach(() => {
  localStorage.clear();
  reloadTabs();
  vi.clearAllMocks();
});

const reveal = (id: string) => {
  renderHook(() => useRevealRequest(positions, canvas));
  act(() => useMindmapStore.getState().requestReveal(id));
};

describe("useRevealRequest", () => {
  it("selects a drawn node and brings it into view, once", () => {
    reveal("drawn");
    expect(useMindmapStore.getState().selectedNodeId).toBe("drawn");
    expect(ensureVisible).toHaveBeenCalledWith(10, 20);
    expect(useMindmapStore.getState().requestedReveal).toBeNull();
    expect(useMindmapStore.getState().subtreeRootId).toBeNull();
  });

  it("enters a node that is not drawn, as the node search does", () => {
    reveal("hidden");
    expect(useMindmapStore.getState().subtreeRootId).toBe("hidden");
  });
});
