import { create } from "zustand";

interface PinCloseStore {
  /** The pinned tab whose closing is waiting for an answer, or `null`. */
  tabId: string | null;
  ask: (tabId: string) => void;
  dismiss: () => void;
}

/**
 * The "close the pinned tab?" question (`docs/spec/tabs.md`). Not persisted: a prompt left open
 * across a restart would be a trap.
 */
export const usePinCloseStore = create<PinCloseStore>()((set) => ({
  tabId: null,
  ask: (tabId) => set({ tabId }),
  dismiss: () => set({ tabId: null }),
}));
