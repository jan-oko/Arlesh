import { useEffect } from "react";
import { savedTabPlaces } from "@/hooks/use-saved-tab-places";
import { isWaiting, useSavedTabsStore } from "@/stores/use-saved-tabs-store";
import { readTabState, writeTabState } from "@/stores/tab-stores";
import { useTabsStore } from "@/stores/use-tabs-store";
import { followed } from "@/utils/saved-tab-link";

/** Has every linked tab hear the version of its Saved Tab the list now holds, hidden ones too. */
function followList(): void {
  const { rows, load, writes } = useSavedTabsStore.getState();
  if (rows === null) return;
  const places = savedTabPlaces(load);
  for (const tab of useTabsStore.getState().tabs) {
    const link = tab.saved;
    // While a write of this window's is out, the list is not yet a version anyone confirmed.
    if (link === null || isWaiting(writes, link.id)) continue;
    const row = rows.find((candidate) => candidate.id === link.id);
    if (row === undefined) continue;
    const result = followed(
      { customTitle: tab.customTitle, state: readTabState(tab.stores) }, link.base, row, places.isGone, new Date(),
    );
    if (result === null) continue;
    const { setSaved, renameTab } = useTabsStore.getState();
    setSaved(tab.id, { id: link.id, base: result.base });
    if (result.customTitle !== null) renameTab(tab.id, result.customTitle);
    if (result.state !== null) writeTabState(tab.stores, result.state);
  }
}

/** Keeps the window's linked tabs following their saved tabs (ADR 0023, decision 7). Mounted once. */
export function useSavedTabFollow(): void {
  useEffect(() => {
    followList();
    return useSavedTabsStore.subscribe((state, previous) => {
      if (state.rows !== previous.rows) followList();
    });
  }, []);
}
