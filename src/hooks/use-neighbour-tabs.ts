import { startTransition, useEffect, useState } from "react";
import { useBoardStore } from "@/stores/use-board-store";
import { useTabCanvasStore } from "@/stores/use-tab-canvas-store";
import { useTabsStore } from "@/stores/use-tabs-store";
import type { TabStores } from "@/stores/tab-stores";
import { TAB_PREPARE_MS } from "@/utils/touch/gestures";
import { whenIdle } from "@/utils/when-idle";

/** A tab the canvas draws: the open one at `0`, and the ones before and after it. */
export interface CanvasTab {
  id: string;
  stores: TabStores;
  offset: -1 | 0 | 1;
}

/**
 * The tabs the phone's canvas has mounted (`docs/spec/touch.md`): the open one and, when
 * `withNeighbours`, the one on each side of it, never more.
 *
 * A neighbour is prepared ahead of the swipe that will show it — one at a time, once the board has
 * loaded and the browser is idle — and at once if a swipe begins first. The tab just left stays
 * mounted, so it neither loads nor scrolls again on the way back.
 */
export function useNeighbourTabs(withNeighbours: boolean): CanvasTab[] {
  const tabs = useTabsStore((s) => s.tabs);
  const activeTabId = useTabsStore((s) => s.activeTabId);
  const moving = useTabCanvasStore((s) => s.moving);
  const boardReady = useBoardStore((s) => !s.isLoading);
  const [prepared, setPrepared] = useState<ReadonlySet<string>>(() => new Set([activeTabId]));

  const found = tabs.findIndex((tab) => tab.id === activeTabId);
  const index = Math.max(found, 0);
  const around: CanvasTab[] = ([0, 1, -1] as const).flatMap((offset) => {
    const tab = tabs[index + offset];
    if (tab === undefined || (offset !== 0 && !withNeighbours)) return [];
    return [{ id: tab.id, stores: tab.stores, offset }];
  });

  // Adjusted while rendering: the open tab is always prepared, and one no longer beside it is let go.
  const openId = around[0]?.id;
  const kept = [...prepared].filter((id) => around.some((tab) => tab.id === id));
  if (openId !== undefined && (!prepared.has(openId) || kept.length !== prepared.size)) {
    setPrepared(new Set([...kept, openId]));
  }

  const waiting = around.filter((tab) => !prepared.has(tab.id)).map((tab) => tab.id);
  const waitingKey = waiting.join(" ");
  useEffect(() => {
    const ids = waitingKey === "" ? [] : waitingKey.split(" ");
    const [next] = ids;
    if (next === undefined) return;
    const prepare = (added: readonly string[]) =>
      startTransition(() => setPrepared((held) => new Set([...held, ...added])));
    if (moving) {
      prepare(ids);
      return;
    }
    if (!boardReady) return;
    return whenIdle(() => prepare([next]), TAB_PREPARE_MS);
  }, [waitingKey, moving, boardReady]);

  return around.filter((tab) => tab.offset === 0 || prepared.has(tab.id));
}
