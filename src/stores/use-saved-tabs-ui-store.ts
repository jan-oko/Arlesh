import { create } from "zustand";

/** Where a floating surface is drawn; `null` centres it at the top of the view. */
export interface SurfaceAnchor {
  x: number;
  y: number;
}

/** What of the saved tabs is on screen. A form opened from the menu goes back to it. */
export type SavedSurface =
  | { kind: "menu"; at: SurfaceAnchor | null }
  | { kind: "save"; tabId: string; at: SurfaceAnchor | null; fromMenu: boolean }
  | { kind: "rename"; rowId: string; at: SurfaceAnchor | null; fromMenu: boolean };

/** The toast a saved-tab action says itself with. */
export interface SavedNotice {
  key: number;
  message: string;
  action?: { label: string; run: () => void };
  /** Stays until replaced: a write that has not been answered. */
  waiting?: boolean;
}

interface SavedTabsUi {
  surface: SavedSurface | null;
  /** The Saved Tab whose place was deleted, while its dialog is open. */
  goneId: string | null;
  notice: SavedNotice | null;
  /** What had the keyboard when the surface opened, to give it back to. */
  returnTo: Element | null;
  show: (surface: SavedSurface) => void;
  /**
   * Closes the surface. `restoreFocus` for a close made from the keyboard or from inside it; a
   * press outside leaves the focus on what was pressed.
   */
  close: (restoreFocus?: boolean) => void;
  showGone: (id: string | null) => void;
  /** Says `notice`, and returns its key. */
  say: (notice: Omit<SavedNotice, "key">) => number;
  /** Takes the notice down; with a key, only if it is still that one. */
  dismiss: (key?: number) => void;
}

let lastNotice = 0;

export const useSavedTabsUiStore = create<SavedTabsUi>()((set, get) => ({
  surface: null,
  goneId: null,
  notice: null,
  returnTo: null,
  show: (surface) =>
    set((state) => ({ surface, returnTo: state.surface === null ? document.activeElement : state.returnTo })),
  close: (restoreFocus = true) => {
    const { returnTo, surface } = get();
    if (surface === null) return;
    set({ surface: null, returnTo: null });
    if (restoreFocus && returnTo instanceof HTMLElement && returnTo.isConnected) returnTo.focus();
  },
  showGone: (goneId) => set({ goneId }),
  say: (notice) => {
    lastNotice += 1;
    set({ notice: { ...notice, key: lastNotice } });
    return lastNotice;
  },
  dismiss: (key) => set((state) => (key === undefined || state.notice?.key === key ? { notice: null } : {})),
}));
