import type { RefObject } from "react";
import { useMindmapStore } from "@/stores/use-mindmap-store";
import { useTabStores } from "@/stores/tab-stores-context";
import { useLiveEffect } from "@/hooks/use-panel";
import type { Position } from "@/utils/tree-layout";

/** The part of the canvas a reveal asks something of. */
interface Canvas {
  ensureVisible: (x: number, y: number) => void;
}

/**
 * Shows a node asked for by name from outside the canvas: one that is drawn is selected and brought
 * into view; one the filter, a collapsed branch or the entered subtree keeps off the canvas is
 * entered, as the node search does.
 */
export function useRevealRequest(positions: ReadonlyMap<string, Position>, canvas: RefObject<Canvas | null>): void {
  const { mindmap } = useTabStores();
  const requested = useMindmapStore((s) => s.requestedReveal);
  useLiveEffect(() => {
    if (requested === null) return;
    const { clearRequestedReveal, selectNode, enterSubtree } = mindmap.getState();
    clearRequestedReveal();
    const position = positions.get(requested);
    if (position === undefined) { enterSubtree(requested); return; }
    selectNode(requested);
    canvas.current?.ensureVisible(position.x, position.y);
  }, [requested, positions, mindmap, canvas]);
}
