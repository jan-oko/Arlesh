import type { TabState } from "@/stores/tab-stores";
import type { Tab } from "@/stores/use-tabs-store";
import { useTabsStore } from "@/stores/use-tabs-store";
import { freshTabState } from "@/stores/tab-persistence";
import { DEFAULT_LIST_FILTER } from "@/utils/list-filter";
import type { ListOnlyPreset } from "@/utils/list-filter";

/**
 * How one of the List View's own options reaches the screen from outside the view: as a tab of its
 * own, or in place of what the one view was showing (the touch layout, which has no tab strip to
 * grow).
 */
export type ListOpening = "tab" | "replace-view";

/** A tab that is the whole board's List View on `option`. */
function isListOn(option: ListOnlyPreset): (tab: Tab) => boolean {
  return ({ stores: { view, listFilter, mindmap } }) => view.getState().view === "list"
    && listFilter.getState().filter.preset === option
    && mindmap.getState().subtreeRootId === null;
}

function listState(option: ListOnlyPreset): TabState {
  const fresh = freshTabState();
  return { ...fresh, view: { ...fresh.view, view: "list" }, listFilter: { ...DEFAULT_LIST_FILTER, preset: option } };
}

/** Shows a List tab on `option`: the one already open, or a new tab after the active one. */
function showListTab(option: ListOnlyPreset): Tab["stores"] {
  const strip = useTabsStore.getState();
  const open = strip.tabs.find(isListOn(option));
  if (open !== undefined) {
    strip.activateTab(open.id);
    return open.stores;
  }
  const id = strip.openTab(listState(option));
  const created = useTabsStore.getState().tabs.find((tab) => tab.id === id);
  if (created === undefined) throw new Error("A tab that was just opened is not in the strip");
  return created.stores;
}

/** Turns the active tab into the List View on `option`, over the whole board. */
function replaceActiveView(option: ListOnlyPreset): Tab["stores"] {
  const { tabs, activeTabId } = useTabsStore.getState();
  const active = tabs.find((tab) => tab.id === activeTabId) ?? tabs[0];
  if (active === undefined) throw new Error("The tab strip is empty, which cannot happen");
  active.stores.view.getState().setView("list");
  active.stores.listFilter.getState().setPreset(option);
  active.stores.mindmap.getState().exitToRoot();
  return active.stores;
}

/** Opens the whole board's List View on `option`, and returns the stores of the tab showing it. */
export function openListOption(option: ListOnlyPreset, opening: ListOpening): Tab["stores"] {
  return opening === "tab" ? showListTab(option) : replaceActiveView(option);
}
