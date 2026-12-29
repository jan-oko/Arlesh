import { startTransition, useEffect, useState } from "react";
import { useBoardStore } from "@/stores/use-board-store";
import type { SharedBoard } from "@/stores/use-board-store";
import { useTabCanvasStore } from "@/stores/use-tab-canvas-store";
import { usePanel } from "@/hooks/use-panel";
import { whenIdle } from "@/utils/when-idle";

/** How long the board must have been quiet before a view beside the one in use takes it in. */
export const PANEL_REFRESH_MS = 2000;

function takeLatest(setBoard: (board: SharedBoard | null) => void): void {
  startTransition(() => setBoard(useBoardStore.getState().viewed));
}

/**
 * The board a view builds its tree from. A board that only changes what nodes already there say is
 * taken in a transition, so a key pressed while the view renders it is not held up; one that adds or
 * removes a node is taken at once, so whoever made the node finds it.
 *
 * A view beside the one in use (`use-panel.ts`) does not render for every change: it takes the board
 * once it has been quiet and the browser is idle, and at once when the tab canvas starts to move.
 */
export function useViewedBoard(): SharedBoard | null {
  const { inUse } = usePanel();
  const [board, setBoard] = useState(() => useBoardStore.getState().viewed);
  useEffect(() => {
    // Whether a change was passed over while the view was not in use.
    let behind = false;
    let cancelRefresh: () => void = () => undefined;
    function catchUp() {
      cancelRefresh();
      behind = false;
      takeLatest(setBoard);
    }
    const stopBoard = useBoardStore.subscribe((state, previous) => {
      if (state.viewed === previous.viewed) return;
      if (!inUse.getState().live) {
        behind = true;
        cancelRefresh();
        cancelRefresh = whenIdle(catchUp, PANEL_REFRESH_MS);
      } else if (state.viewedIn === "transition") startTransition(() => setBoard(state.viewed));
      else setBoard(state.viewed);
    });
    // As it comes into use, or as the canvas uncovers it. Subscribed, not read while rendering:
    // a view that is up to date does not render for either.
    const stopInUse = inUse.subscribe((next) => {
      if (next.live && behind) catchUp();
    });
    const stopCanvas = useTabCanvasStore.subscribe((state) => {
      if (state.moving && behind) catchUp();
    });
    // What landed between the render and the subscription.
    takeLatest(setBoard);
    return () => {
      cancelRefresh();
      stopBoard();
      stopInUse();
      stopCanvas();
    };
  }, [inUse]);
  return board;
}
