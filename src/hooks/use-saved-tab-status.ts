import { useCallback, useSyncExternalStore } from "react";
import { isWaiting, useSavedTabsStore } from "@/stores/use-saved-tabs-store";
import { readTabState } from "@/stores/tab-stores";
import type { Tab } from "@/stores/use-tabs-store";
import { differs, hasAnythingToSave, type SavedContent } from "@/utils/saved-tab-setup";

/** How an open tab stands to the saved tabs. */
export interface SavedTabStatus {
  /**
   * What the tab is linked to, or `null` for an ordinary tab — which a tab whose Saved Tab is gone
   * from the list reads as. Before the first board it is what the tab last heard.
   */
  content: SavedContent | null;
  /** Whether the tab differs from it: what puts the dot on the tab. */
  changed: boolean;
  /** Whether Update has anything to save, and may be pressed. */
  canUpdate: boolean;
}

const UNCHANGED = "";
const CHANGED = "changed";
const HISTORIES = "histories";

/** The tab's link to the saved list, following its live state. */
export function useSavedTabStatus(tab: Tab | undefined): SavedTabStatus {
  const link = tab?.saved ?? null;
  const rows = useSavedTabsStore((s) => s.rows);
  const waiting = useSavedTabsStore((s) => link !== null && isWaiting(s.writes, link.id));
  const content: SavedContent | null = link === null
    ? null
    : rows === null ? link.base : rows.find((row) => row.id === link.id) ?? null;

  const subscribe = useCallback(
    (onChange: () => void) => {
      if (tab === undefined) return () => {};
      const { view, filter, listFilter, mindmap } = tab.stores;
      const stops = [view, filter, listFilter, mindmap].map((store) => store.subscribe(onChange));
      return () => stops.forEach((stop) => stop());
    },
    [tab],
  );
  const difference = useSyncExternalStore(subscribe, () => {
    if (tab === undefined || content === null) return UNCHANGED;
    const now = { customTitle: tab.customTitle, state: readTabState(tab.stores) };
    if (differs(now, content)) return CHANGED;
    return hasAnythingToSave(now, content) ? HISTORIES : UNCHANGED;
  });

  return {
    content,
    changed: difference === CHANGED,
    canUpdate: difference !== UNCHANGED && rows !== null && !waiting,
  };
}
