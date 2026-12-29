import { create } from "zustand";

/**
 * Whether the touch layout's tab list is up. Its own store because two places open it: the control
 * in the top bar and a swipe up on the bottom bars.
 */
interface TabListStore {
  isOpen: boolean;
  open: () => void;
  close: () => void;
}

export const useTabListStore = create<TabListStore>()((set) => ({
  isOpen: false,
  open: () => set({ isOpen: true }),
  close: () => set({ isOpen: false }),
}));
