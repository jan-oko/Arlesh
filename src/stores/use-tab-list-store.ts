import { create } from "zustand";

/**
 * Whether the touch layout's tab list is up. Its own store because two places open it: the control
 * in the top bar and a swipe up on the bottom bars.
 */
interface TabListStore {
  isOpen: boolean;
  /** The tab whose hold menu is open in the list, or `null`. */
  menuId: string | null;
  open: () => void;
  close: () => void;
  /** Holding a tab opens its menu, and holding it again closes it. */
  toggleMenu: (tabId: string) => void;
  closeMenu: () => void;
}

export const useTabListStore = create<TabListStore>()((set) => ({
  isOpen: false,
  menuId: null,
  open: () => set({ isOpen: true, menuId: null }),
  close: () => set({ isOpen: false, menuId: null }),
  toggleMenu: (tabId) => set((s) => ({ menuId: s.menuId === tabId ? null : tabId })),
  closeMenu: () => set({ menuId: null }),
}));
