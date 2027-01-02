import { create } from "zustand";
import type { TabState, TabStores } from "@/stores/tab-stores";
import { createTabStores, readTabState } from "@/stores/tab-stores";
import { setActiveTabStores } from "@/stores/tab-stores-context";
import type { PersistedTab } from "@/stores/tab-persistence";
import {
  freshTabState, legacyTabState, readPersistedTabs, writePersistedTabs,
} from "@/stores/tab-persistence";
import { canMove, insertionIndex } from "@/utils/pinned-tabs";
import { rejoinedScope, type SavedLink } from "@/utils/saved-tab-link";
import type { FilterState } from "@/utils/filter-tree";
import { BOOTSTRAP_WINDOW_LABEL, currentWindowLabel } from "@/api/window-label";

/**
 * Which window this store is the tab strip of.
 *
 * Read once, at module scope, because it never changes: a webview belongs to one window for its
 * whole life. Every window runs its own copy of this module over its own key in the one shared
 * `localStorage`, which is the whole of what keeps two windows' tabs apart — the store itself never
 * learns that there is more than one window.
 */
const WINDOW_LABEL = currentWindowLabel();

/** One open tab: an identity, the two labels it may carry, and its own stores. */
export interface Tab {
  id: string;
  /** The subtree root's title, or `null` for a tab showing the whole tree. Derived, and rewritten
   * from the subtree descriptor every time the tab is navigated — never a place to put a name. */
  title: string | null;
  /** The name the user gave this tab, which wins over `title` while it is set; `null` when none. */
  customTitle: string | null;
  /** Pinned on this device: it stands first and asks before it closes. */
  pinned: boolean;
  /** The Saved Tab it is linked to, with the version it last heard; `null` for an ordinary tab. */
  saved: SavedLink | null;
  stores: TabStores;
}

/** What a tab opened from a Saved Tab carries beside its state. */
export interface TabOpening {
  customTitle: string;
  saved: SavedLink;
}

interface TabsStore {
  tabs: Tab[];
  activeTabId: string;
  /** Opens a tab after the active one (and after the pinned ones) and activates it. Returns its id. */
  openTab: (state?: TabState, opening?: TabOpening) => string;
  /** Closes a tab. Returns false — and changes nothing — when it is the only tab left. */
  closeTab: (id: string) => boolean;
  activateTab: (id: string) => void;
  /** Activates the nth tab (0-based); a position past the end does nothing. */
  activateAt: (index: number) => void;
  /** Moves `delta` tabs along the strip, wrapping at both ends. */
  cycleTab: (delta: number) => void;
  /** Reorders the strip by dropping the tab at `fromIndex` at `toIndex`, within its own group. */
  moveTab: (fromIndex: number, toIndex: number) => void;
  setTabTitle: (id: string, title: string | null) => void;
  /** Names a tab, or — given a blank name — takes the name off and hands it back to `title`. */
  renameTab: (id: string, name: string) => void;
  /** Pins a tab, last of the pinned ones, or unpins it, first of the others. */
  setPinned: (id: string, pinned: boolean) => void;
  /** Links a tab to a Saved Tab, or records the version of it the tab has now heard. */
  setSaved: (id: string, saved: SavedLink | null) => void;
  /** Opens a tab handed over by another window, as {@link TabsStore.openTab} places one, and activates it. */
  adoptTab: (tab: PersistedTab) => void;
}

/**
 * A fresh tab id.
 *
 * Exported because a tab can now be created **outside** this store: a new window's first tab is
 * written to storage before that window exists to hold it. One function decides what a tab id
 * looks like, so the two routes cannot drift into two answers.
 */
export function newTabId(): string {
  return crypto.randomUUID();
}

/**
 * Writes the whole strip down. Called for any change that alters what a restart should restore —
 * including changes made *inside* a tab, which the per-tab subscriptions below forward here.
 */
function saveTabs(): void {
  const { tabs, activeTabId } = useTabsStore.getState();
  writePersistedTabs(WINDOW_LABEL, { activeTabId, tabs: tabs.map(persistTab) });
}

/**
 * A tab in the shape it is written down in — and handed to another window in.
 *
 * One shape for both, because a tab that moves between windows and a tab that comes back after a
 * restart are the same tab arriving by two routes; giving the move its own wire format would be a
 * second description of a tab, free to drift from the first.
 */
export function persistTab(tab: Tab): PersistedTab {
  return {
    id: tab.id,
    title: tab.title,
    customTitle: tab.customTitle,
    pinned: tab.pinned,
    saved: tab.saved,
    state: readTabState(tab.stores),
  };
}

/** Whether a change of filter was the scope being picked or cleared, rather than anything else. */
function scopePicked(next: FilterState, previous: FilterState): boolean {
  return next.planScope !== previous.planScope
    || (previous.planScopeFollows !== undefined && next.planScopeFollows === undefined);
}

/** Picking a linked tab's saved current scope again makes it follow again (ADR 0023, decision 5). */
function followSavedScopeAgain(id: string, stores: TabStores): void {
  const base = useTabsStore.getState().tabs.find((tab) => tab.id === id)?.saved?.base;
  if (base === undefined) return;
  const { filter } = stores.filter.getState();
  const next = rejoinedScope(filter, base, new Date());
  if (next !== filter) stores.filter.setState({ filter: next });
}

/**
 * Builds a tab and wires the four stores whose state outlives a restart back to the save.
 *
 * Only a change that is actually persisted triggers a write — a selection or a collapsed node is
 * per-tab working state and would otherwise write the strip down on every arrow key.
 */
function makeTab({ id, title, customTitle, pinned, saved, state }: PersistedTab): Tab {
  const stores = createTabStores(state);
  stores.view.subscribe(saveTabs);
  stores.filter.subscribe((s, previous) => {
    if (s.filter === previous.filter) return;
    if (scopePicked(s.filter, previous.filter)) followSavedScopeAgain(id, stores);
    saveTabs();
  });
  stores.listFilter.subscribe((s, previous) => { if (s.filter !== previous.filter) saveTabs(); });
  stores.mindmap.subscribe((s, previous) => {
    if (s.subtreeRootId !== previous.subtreeRootId || s.expandedHabitGroupIds !== previous.expandedHabitGroupIds) saveTabs();
  });
  return { id, title, customTitle, pinned, saved, stores };
}

/**
 * The strip as it comes back from storage, or a single tab carrying whatever a pre-tabs session
 * had, or — for a first run — one default tab. An existing user always gets their view back as one
 * tab rather than a blank board.
 */
function initialTabs(): { tabs: Tab[]; activeTabId: string } {
  const persisted = readPersistedTabs(WINDOW_LABEL);
  if (persisted !== null) {
    return {
      tabs: persisted.tabs.map((tab) => makeTab(tab)),
      activeTabId: persisted.activeTabId,
    };
  }
  const id = newTabId();
  // The pre-tabs session belongs to the window that would have had it, which is the only window a
  // session written before windows existed ever had. A torn-off window starts fresh.
  const legacy = WINDOW_LABEL === BOOTSTRAP_WINDOW_LABEL ? legacyTabState() : null;
  const state = legacy ?? freshTabState();
  return { tabs: [makeTab({ id, title: null, customTitle: null, pinned: false, saved: null, state })], activeTabId: id };
}

/**
 * The tabs themselves — which are open, their order, and which one is active. The only new store
 * tabs introduce; everything a tab *contains* lives in the per-tab instances it holds.
 *
 * Closing the last tab is refused here rather than handled: an empty strip is not a state the app
 * has, and what should happen instead — closing the window — is not a store's business. See
 * `use-tab-commands`.
 */
export const useTabsStore = create<TabsStore>()((set, get) => ({
  ...initialTabs(),

  openTab: (state = freshTabState(), opening) => {
    const id = newTabId();
    set((s) => {
      const tabs = [...s.tabs];
      tabs.splice(insertionIndex(s.tabs, s.activeTabId, false), 0, makeTab({
        id, title: null, customTitle: opening?.customTitle ?? null, pinned: false, saved: opening?.saved ?? null, state,
      }));
      return { tabs, activeTabId: id };
    });
    return id;
  },

  closeTab: (id) => {
    const { tabs, activeTabId } = get();
    if (tabs.length <= 1) return false;
    const at = tabs.findIndex((tab) => tab.id === id);
    if (at === -1) return false;
    const remaining = tabs.filter((tab) => tab.id !== id);
    // Closing the active tab hands focus to its right-hand neighbour, or to the new last tab.
    const successor = remaining[Math.min(at, remaining.length - 1)];
    set({ tabs: remaining, activeTabId: id === activeTabId && successor !== undefined ? successor.id : activeTabId });
    return true;
  },

  activateTab: (id) => {
    if (get().tabs.some((tab) => tab.id === id)) set({ activeTabId: id });
  },

  activateAt: (index) => {
    const tab = get().tabs[index];
    if (tab !== undefined) set({ activeTabId: tab.id });
  },

  cycleTab: (delta) => {
    const { tabs, activeTabId } = get();
    const at = tabs.findIndex((tab) => tab.id === activeTabId);
    if (at === -1) return;
    const next = tabs[((at + delta) % tabs.length + tabs.length) % tabs.length];
    if (next !== undefined) set({ activeTabId: next.id });
  },

  moveTab: (fromIndex, toIndex) => {
    const current = get().tabs;
    const moved = current[fromIndex];
    if (moved === undefined || !canMove(current, fromIndex, toIndex)) return;
    const tabs = [...current];
    tabs.splice(fromIndex, 1);
    tabs.splice(toIndex, 0, moved);
    set({ tabs });
  },

  // Written on every publish of the subtree descriptor, so an unchanged label must not `set` at
  // all: a no-op `set` still notifies, and every notification writes the strip to storage.
  setTabTitle: (id, title) => {
    const current = get().tabs;
    const tab = current.find((candidate) => candidate.id === id);
    if (tab === undefined || tab.title === title) return;
    set({ tabs: current.map((candidate) => (candidate.id === id ? { ...candidate, title } : candidate)) });
  },

  // A name lives *beside* the derived label rather than in it: `setTabTitle` keeps writing `title`
  // on every navigation, so a name written there would vanish the next time the tab moved. Blanking
  // the name is how you get the derived label back — and it is correct the moment it reappears,
  // because it was maintained all along.
  renameTab: (id, name) => {
    const trimmed = name.trim();
    const customTitle = trimmed === "" ? null : trimmed;
    const current = get().tabs;
    const tab = current.find((candidate) => candidate.id === id);
    if (tab === undefined || tab.customTitle === customTitle) return;
    set({ tabs: current.map((candidate) => (candidate.id === id ? { ...candidate, customTitle } : candidate)) });
  },

  // The tab goes where the two groups meet, which is both "last of the pinned" and "first of the
  // others".
  setPinned: (id, pinned) => {
    const current = get().tabs;
    const tab = current.find((candidate) => candidate.id === id);
    if (tab === undefined || tab.pinned === pinned) return;
    const others = current.filter((candidate) => candidate.id !== id);
    others.splice(others.filter((candidate) => candidate.pinned).length, 0, { ...tab, pinned });
    set({ tabs: others });
  },

  setSaved: (id, saved) => {
    const current = get().tabs;
    if (!current.some((candidate) => candidate.id === id)) return;
    set({ tabs: current.map((candidate) => (candidate.id === id ? { ...candidate, saved } : candidate)) });
  },

  // The arriving tab keeps its own id where it can, so a tab that is moved and moved back is the
  // same tab throughout. Ids are minted per window and a collision is only possible when a tab
  // comes back to a window that has since opened one of its own with that id — in which case the
  // arriving tab takes a new id, because two tabs with one id is the worse of the two problems.
  adoptTab: (tab) => {
    set((s) => {
      // A tab that is already here is the same tab arriving twice — a hand-over retried, or one
      // delivered twice — and adopting it again would make two of one tab. It is shown, not added.
      if (s.tabs.some((candidate) => candidate.id === tab.id)) return { activeTabId: tab.id };
      const tabs = [...s.tabs];
      tabs.splice(insertionIndex(s.tabs, s.activeTabId, tab.pinned), 0, makeTab(tab));
      return { tabs, activeTabId: tab.id };
    });
  },
}));

/** Keeps the provider-less readers (`useViewStore.getState()`, and tests) on the active tab. */
function publishActive(): void {
  const { tabs, activeTabId } = useTabsStore.getState();
  const active = tabs.find((tab) => tab.id === activeTabId) ?? tabs[0];
  if (active === undefined) throw new Error("The tab strip is empty, which cannot happen");
  setActiveTabStores(active.stores);
}

/**
 * Rebuilds the strip from storage, exactly as launching the app does — the restore path, callable.
 * Every tab is replaced, so anything a tab was holding in working state is gone.
 */
export function reloadTabs(): void {
  useTabsStore.setState(initialTabs());
}

publishActive();
useTabsStore.subscribe((state, previous) => {
  if (state.activeTabId !== previous.activeTabId || state.tabs !== previous.tabs) publishActive();
  saveTabs();
});
