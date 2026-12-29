import { createContext } from "react";
import { createStore, type StoreApi } from "zustand";
import type { TabStores } from "@/stores/tab-stores";

/**
 * The panel of the phone's tab canvas a view is drawn in (`docs/spec/touch.md`).
 *
 * A panel beside the view in use is only drawn: it takes no keys, publishes no command or selection,
 * holds no keyboard capture and shows no toast. Whether it is in use is a store rather than a value,
 * so a swipe that changes it runs the effects that care and renders neither view.
 */
export interface Panel {
  /** The tab the panel draws; `null` for whichever tab is open. */
  tabId: string | null;
  /**
   * That tab's stores; `null` leaves them to `TabStoresContext`. A panel carries its own here
   * because React renders every reader of a context whose outer provider changes, a nearer
   * provider notwithstanding, and this context's value never changes.
   */
  stores: TabStores | null;
  inUse: StoreApi<{ live: boolean }>;
}

export function createPanel(tabId: string | null, stores: TabStores | null, live: boolean): Panel {
  return { tabId, stores, inUse: createStore<{ live: boolean }>()(() => ({ live })) };
}

/** The only view there is: the desktop's, and every view rendered on its own. */
export const PanelContext = createContext<Panel>(createPanel(null, null, true));
