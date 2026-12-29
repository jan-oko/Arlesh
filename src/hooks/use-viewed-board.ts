import { startTransition, useEffect, useState } from "react";
import { useBoardStore } from "@/stores/use-board-store";
import type { SharedBoard } from "@/stores/use-board-store";

/**
 * The board a view builds its tree from. A board that only changes what nodes already there say is
 * taken in a transition, so a key pressed while the view renders it is not held up; one that adds or
 * removes a node is taken at once, so whoever made the node finds it.
 */
export function useViewedBoard(): SharedBoard | null {
  const [board, setBoard] = useState(() => useBoardStore.getState().viewed);
  useEffect(() => {
    const stop = useBoardStore.subscribe((state, previous) => {
      if (state.viewed === previous.viewed) return;
      if (state.viewedIn === "transition") startTransition(() => setBoard(state.viewed));
      else setBoard(state.viewed);
    });
    // What landed between the render and the subscription.
    startTransition(() => setBoard(useBoardStore.getState().viewed));
    return stop;
  }, []);
  return board;
}
