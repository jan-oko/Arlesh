import { useEffect } from "react";
import { useTabsStore } from "@/stores/use-tabs-store";
import { followCurrent, msToDayTurn } from "@/utils/current-scope";

/**
 * The longest one wait lasts. A timer set for the turn of the day does not run on time if the
 * machine sleeps through it, so the window also looks again this often.
 */
const LONGEST_WAIT_MS = 60_000;

/** Moves every tab that follows the current scope onto it, the hidden ones too. */
function moveTabsOn(): void {
  const now = new Date();
  for (const { stores } of useTabsStore.getState().tabs) {
    const { filter } = stores.filter.getState();
    const next = followCurrent(filter, now);
    if (next !== filter) stores.filter.setState({ filter: next });
  }
}

/** Keeps the window's following tabs on the current day, week, month or season. Mounted once. */
export function useCurrentScopes(): void {
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout>;
    function wait() {
      timer = setTimeout(() => { moveTabsOn(); wait(); }, Math.min(msToDayTurn(new Date()), LONGEST_WAIT_MS));
    }

    moveTabsOn();
    wait();
    document.addEventListener("visibilitychange", moveTabsOn);
    window.addEventListener("focus", moveTabsOn);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", moveTabsOn);
      window.removeEventListener("focus", moveTabsOn);
    };
  }, []);
}
