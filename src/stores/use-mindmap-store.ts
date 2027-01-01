import { createStore, type StoreApi } from "zustand";
import { tabStoreHook } from "@/stores/tab-stores-context";

export interface PendingToast {
  nodeId: string;
  message: string;
}

/** One level above the one you are in: a step on the breadcrumb, and a way back out to that level. */
export interface SubtreeCrumb {
  /** The subtree to re-root at — `null` is the true root, which is nobody's subtree. */
  id: string | null;
  title: string;
}

/** Data the top bar needs to draw the subtree breadcrumb. Pushed by whichever view is mounted, via
 * `use-subtree-nav` — the top bar holds no tree of its own. */
export interface SubtreeNav {
  /**
   * Every level above the one you are in, the true root first. **Never empty** while a subtree is
   * entered: the shallowest subtree there is still sits under the true root.
   */
  ancestors: readonly SubtreeCrumb[];
  /** The subtree you are currently inside. Named in the bar, since it is trimmed from the paths. */
  currentTitle: string;
}

/** The open wait a notification asks the view to show. */
export interface RequestedWait {
  /** The wait's id, as the board and the push name it. */
  id: string;
  /** Whether to focus its box (a keyboard has `Q`'s focus; a phone must not raise its keyboard). */
  focus: boolean;
}

export interface MindmapStore {
  selectedNodeId: string | null;
  selectedNodeIds: ReadonlySet<string>;
  subtreeRootId: string | null;
  collapsedNodeIds: ReadonlySet<string>;
  /**
   * The folded Habit-history nodes the user has opened — the run of passed iterations, and each
   * scope level inside it.
   *
   * The inverse of `collapsedNodeIds`, because the default is the inverse: every one of them is
   * drawn shut on each load, so "not listed" has to mean folded, and only an opening is worth
   * writing down.
   */
  expandedHabitGroupIds: ReadonlySet<string>;
  pendingToast: PendingToast | null;
  /**
   * A node some other part of the app asked this tab to select, not yet taken by the view: a
   * tapped or clicked notification names the Task of its question here. The List View takes it
   * (selects the row, which scrolls into view) and clears it. Working state, never persisted.
   */
  requestedSelection: string | null;
  /** A node the Mindmap is asked to select and bring into view (`use-reveal-request.ts`). */
  requestedReveal: string | null;
  /**
   * The open wait a notification is about, with whether to put the keyboard in its box, not yet
   * found drawn. The List View takes it once the box is on screen: it scrolls the box into view and,
   * where `focus` is set, focuses it as `Q` does. Working state, never persisted.
   */
  requestedWait: RequestedWait | null;
  subtreeNav: SubtreeNav | null;
  /**
   * Whether the node search is open. Per tab, and **not** persisted — it is working state.
   *
   * The flag lives here rather than in a view's own `useState` because `Ctrl+O` is a global
   * binding: the global table's context comes from `ActiveTab`, which holds no tree and so cannot
   * build the search list itself. The chord raises the flag; whichever view is mounted draws the
   * modal, because that is where the loaded tree already is.
   */
  searchOpen: boolean;

  selectNode: (id: string | null) => void;
  /**
   * Asks this tab's view to select `id` once it can, and to show `wait` if given; see
   * {@link MindmapStore.requestedSelection} and {@link MindmapStore.requestedWait}.
   */
  requestReveal: (id: string) => void;
  clearRequestedReveal: () => void;
  requestSelection: (id: string, wait?: RequestedWait) => void;
  /** The view took the request. */
  clearRequestedSelection: () => void;
  /** The wait's box was shown, or never came. */
  clearRequestedWait: () => void;
  addToSelection: (id: string) => void;
  setSelection: (ids: ReadonlySet<string>, anchorId: string) => void;
  enterSubtree: (id: string) => void;
  exitSubtree: (parentSubtreeId: string | null) => void;
  exitToRoot: () => void;
  toggleCollapsed: (id: string) => void;
  toggleGroupExpanded: (id: string) => void;
  /**
   * Opens a whole subtree in one step: the ordinary nodes stop being collapsed and the fold's
   * nodes start being expanded.
   *
   * Two sets, because the two mechanisms are inverted relative to each other, and one action
   * rather than a loop of toggles, because a toggle would shut whatever was already open and
   * because the canvas should relayout once, not once per node. `subtree-toggle.ts` works out
   * which ids go in which set.
   */
  expandSubtree: (collapsedIdsToClear: ReadonlySet<string>, habitGroupIdsToOpen: ReadonlySet<string>) => void;
  /**
   * Shuts a whole subtree in one step — the mirror of `expandSubtree`, down to which set each kind
   * of node is written to: the ordinary nodes are *added* to the collapsed set, the fold's nodes
   * are *removed* from the opened one, because absent means open for the first and shut for the
   * second.
   *
   * It descends past the node the gesture was aimed at rather than merely shutting it, so that the
   * single-node `Ctrl+/` afterwards opens a run one level at a time again instead of finding the
   * levels inside it still open.
   */
  collapseSubtree: (collapsedIdsToAdd: ReadonlySet<string>, habitGroupIdsToShut: ReadonlySet<string>) => void;
  /**
   * A created node got its real id (ADR 0012, decision 8): everything this tab keys by the
   * temporary id is keyed by the real one from the same render on. A no-op for a tab that holds none.
   */
  renameNodeId: (from: string, to: string) => void;
  /**
   * Placeholders left the board unanswered (their create was refused or cancelled): the selection
   * moves to `fallbackId`, where it was on one of them, and they are forgotten everywhere.
   */
  dropNodeIds: (ids: ReadonlySet<string>, fallbackId: string | null) => void;
  showToast: (toast: PendingToast) => void;
  clearToast: () => void;
  openSearch: () => void;
  closeSearch: () => void;
  setSubtreeNav: (nav: SubtreeNav | null) => void;
}

/**
 * Where **one tab** is and what it has picked: its subtree root, its selection, its collapsed
 * nodes and its pending toast. Both views in a tab share this store, which is why entering a
 * subtree in the List View and switching to the Mindmap leaves you in the same place — and why
 * doing it in one tab leaves every other tab where it was.
 *
 * The clipboard used to live here and no longer does: it is app-wide (`use-clipboard-store`).
 */
export function createMindmapStore(
  subtreeRootId: string | null = null,
  expandedHabitGroupIds: ReadonlySet<string> = new Set(),
): StoreApi<MindmapStore> {
  return createStore<MindmapStore>()((set) => ({
    selectedNodeId: null,
    selectedNodeIds: new Set(),
    subtreeRootId,
    collapsedNodeIds: new Set(),
    expandedHabitGroupIds,
    pendingToast: null,
    requestedSelection: null,
    requestedReveal: null,
    requestedWait: null,
    subtreeNav: null,
    searchOpen: false,

    selectNode: (id) =>
      set({
        selectedNodeId: id,
        selectedNodeIds: id !== null ? new Set([id]) : new Set(),
      }),

    addToSelection: (id) =>
      set((state) => {
        const next = new Set(state.selectedNodeIds);
        if (next.has(id)) {
          next.delete(id);
          const newAnchor = next.size > 0 ? (next.values().next().value ?? null) : null;
          return { selectedNodeIds: next, selectedNodeId: newAnchor };
        }
        next.add(id);
        return { selectedNodeIds: next };
      }),

    setSelection: (ids, anchorId) =>
      set({ selectedNodeIds: ids, selectedNodeId: anchorId }),

    enterSubtree: (id) =>
      set({ subtreeRootId: id, selectedNodeId: id, selectedNodeIds: new Set([id]) }),

    exitSubtree: (parentSubtreeId) =>
      set((state) => ({
        subtreeRootId: parentSubtreeId,
        selectedNodeId: state.subtreeRootId,
        selectedNodeIds: state.subtreeRootId !== null ? new Set([state.subtreeRootId]) : new Set(),
      })),

    exitToRoot: () =>
      set({ subtreeRootId: null, selectedNodeId: null, selectedNodeIds: new Set() }),

    setSubtreeNav: (subtreeNav) => set({ subtreeNav }),

    toggleCollapsed: (id) =>
      set((state) => {
        const next = new Set(state.collapsedNodeIds);
        if (next.has(id)) {
          next.delete(id);
        } else {
          next.add(id);
        }
        return { collapsedNodeIds: next };
      }),

    toggleGroupExpanded: (id) =>
      set((state) => {
        const next = new Set(state.expandedHabitGroupIds);
        if (next.has(id)) next.delete(id);
        else next.add(id);
        return { expandedHabitGroupIds: next };
      }),

    expandSubtree: (collapsedIdsToClear, habitGroupIdsToOpen) =>
      set((state) => {
        const collapsed = new Set(state.collapsedNodeIds);
        for (const id of collapsedIdsToClear) collapsed.delete(id);
        const expanded = new Set(state.expandedHabitGroupIds);
        for (const id of habitGroupIdsToOpen) expanded.add(id);
        return { collapsedNodeIds: collapsed, expandedHabitGroupIds: expanded };
      }),

    collapseSubtree: (collapsedIdsToAdd, habitGroupIdsToShut) =>
      set((state) => {
        const collapsed = new Set(state.collapsedNodeIds);
        for (const id of collapsedIdsToAdd) collapsed.add(id);
        const expanded = new Set(state.expandedHabitGroupIds);
        for (const id of habitGroupIdsToShut) expanded.delete(id);
        return { collapsedNodeIds: collapsed, expandedHabitGroupIds: expanded };
      }),

    renameNodeId: (from, to) =>
      set((state) => {
        const swap = (ids: ReadonlySet<string>): ReadonlySet<string> =>
          ids.has(from) ? new Set([...ids].map((id) => (id === from ? to : id))) : ids;
        return {
          selectedNodeId: state.selectedNodeId === from ? to : state.selectedNodeId,
          selectedNodeIds: swap(state.selectedNodeIds),
          collapsedNodeIds: swap(state.collapsedNodeIds),
          expandedHabitGroupIds: swap(state.expandedHabitGroupIds),
          subtreeRootId: state.subtreeRootId === from ? to : state.subtreeRootId,
        };
      }),

    dropNodeIds: (ids, fallbackId) =>
      set((state) => {
        const without = (held: ReadonlySet<string>): ReadonlySet<string> =>
          [...held].some((id) => ids.has(id)) ? new Set([...held].filter((id) => !ids.has(id))) : held;
        const lostAnchor = state.selectedNodeId !== null && ids.has(state.selectedNodeId);
        const selectedNodeIds = lostAnchor && fallbackId !== null ? new Set([fallbackId]) : without(state.selectedNodeIds);
        return {
          selectedNodeId: lostAnchor ? fallbackId : state.selectedNodeId,
          selectedNodeIds,
          collapsedNodeIds: without(state.collapsedNodeIds),
          subtreeRootId: state.subtreeRootId !== null && ids.has(state.subtreeRootId) ? fallbackId : state.subtreeRootId,
        };
      }),

    requestReveal: (id) => set({ requestedReveal: id }),
    clearRequestedReveal: () => set({ requestedReveal: null }),
    requestSelection: (id, wait) => set({ requestedSelection: id, requestedWait: wait ?? null }),
    clearRequestedWait: () => set({ requestedWait: null }),
    clearRequestedSelection: () => set({ requestedSelection: null }),
    showToast: (toast) => set({ pendingToast: toast }),
    clearToast: () => set({ pendingToast: null }),

    openSearch: () => set({ searchOpen: true }),
    closeSearch: () => set({ searchOpen: false }),
  }));
}

export const useMindmapStore = tabStoreHook<MindmapStore>((stores) => stores.mindmap);
