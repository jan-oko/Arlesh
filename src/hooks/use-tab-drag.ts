import { useMemo } from "react";
import { useRowDrag, type DraggedRow, type RowDragging, type RowSource } from "@/hooks/use-row-drag";
import { useTabsStore } from "@/stores/use-tabs-store";
import { groupOf } from "@/utils/pinned-tabs";

export type TabRowDrag = DraggedRow;
export type TabDrag = RowDragging;

/**
 * Reordering the phone's tab list by its grips (`docs/spec/touch.md`). The order is written once,
 * on the drop, through the store's `moveTab`, and a tab stays in its own group, pinned or not.
 */
export function useTabDrag(): TabDrag {
  const tabs = useTabsStore((s) => s.tabs);
  const source = useMemo<RowSource>(
    () => ({
      ids: () => tabs.map((tab) => tab.id),
      boundsOf: (from) => groupOf(tabs, from),
      drop: (_, from, to) => useTabsStore.getState().moveTab(from, to),
    }),
    [tabs],
  );
  return useRowDrag(source);
}
