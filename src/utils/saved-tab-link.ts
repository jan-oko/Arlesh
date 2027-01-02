// What links an open tab to a Saved Tab (ADR 0023, decision 7): the version the tab last heard, the
// state a setup opens as, and what a tab does when a newer version is heard. Pure: no store, and
// `now` is a parameter.

import type { TabState } from "@/stores/tab-stores";
import type { FilterState } from "@/utils/filter-tree";
import { currentScopeKey, followableKind } from "@/utils/current-scope";
import { sameScopeKey } from "@/utils/scope-key";
import {
  differs, nodeKeyOf, placeOf, readSetup, resolveScope, scopeOnUpdate, writeSetup,
} from "@/utils/saved-tab-setup";
import type { SavedContent, SavedPlace, SavedScope, SetupTab } from "@/utils/saved-tab-setup";

/** A tab's link: which Saved Tab, and the whole content of it as the tab last heard it. */
export interface SavedLink {
  id: string;
  base: SavedContent;
}

/** The content of a row, without what is not compared or sent (its id, order and date). */
export function contentOf({ name, place, setup }: SavedContent): SavedContent {
  return { name, place, setup };
}

/** Whether two versions are the same one, as stored. */
export function sameContent(a: SavedContent, b: SavedContent): boolean {
  return a.name === b.name && a.setup === b.setup && nodeKeyOf(a.place) === nodeKeyOf(b.place);
}

/** The state a Saved Tab opens as: a current scope resolved to today's, and followed from then on. */
export function tabStateOf(content: SavedContent, now: Date): TabState {
  const { view, filter, listFilter, expandedHabitGroupIds } = readSetup(content.setup);
  const { planScope, ...rest } = filter;
  return {
    subtreeRootId: nodeKeyOf(content.place),
    view,
    filter: {
      ...rest,
      planScope: resolveScope(planScope, now),
      ...(planScope?.kind === "current" ? { planScopeFollows: planScope.scope } : {}),
    },
    listFilter,
    expandedHabitGroupIds,
  };
}

/** What a tab does on hearing a newer version. */
export interface Followed {
  base: SavedContent;
  customTitle: string | null;
  /** The state to take, or `null` for a tab that was changed here and stays as it is. */
  state: TabState | null;
}

/**
 * What a linked tab does when `row` is heard for its Saved Tab, or `null` when it is the version the
 * tab already has. A tab that still matched `base` takes the new one, keeping its opened Habit
 * histories, and never moves to a place that is gone. A changed tab keeps its changes; only its
 * name follows, and only if it was still the old one.
 */
export function followed(
  tab: SetupTab,
  base: SavedContent,
  row: SavedContent,
  isGone: (place: SavedPlace | null) => boolean,
  now: Date,
): Followed | null {
  if (sameContent(base, row)) return null;
  const next = contentOf(row);
  if (differs(tab, base)) {
    return { base: next, customTitle: tab.customTitle === base.name ? next.name : tab.customTitle, state: null };
  }
  const opened = tabStateOf(next, now);
  const subtreeRootId = isGone(next.place) ? tab.state.subtreeRootId : opened.subtreeRootId;
  return {
    base: next,
    customTitle: next.name,
    state: { ...opened, subtreeRootId, expandedHabitGroupIds: tab.state.expandedHabitGroupIds },
  };
}

/**
 * `filter` following again, when the scope picked is the current one of the kind the Saved Tab
 * follows; otherwise `filter` itself. Picking clears what a tab follows, and this is how picking
 * the saved scope again takes the dot away.
 */
export function rejoinedScope(filter: FilterState, base: SavedContent, now: Date): FilterState {
  if (filter.planScopeFollows !== undefined || filter.planScope === null) return filter;
  const saved = readSetup(base.setup).filter.planScope;
  const kind = saved?.kind === "current" ? followableKind(saved.scope) : undefined;
  if (kind === undefined || !sameScopeKey(filter.planScope, currentScopeKey(kind, now))) return filter;
  return { ...filter, planScopeFollows: kind };
}

/** What a first save stores for a tab, with `scope` as the scope chosen in the field. */
export function newContent(state: TabState, name: string, scope: SavedScope): SavedContent {
  return { name, place: placeOf(state.subtreeRootId), setup: writeSetup(null, state, scope) };
}

/** What an Update stores over `row`: the tab's name and setup, keeping what this build cannot read. */
export function updatedContent(state: TabState, name: string, row: SavedContent, now: Date): SavedContent {
  return {
    name,
    place: placeOf(state.subtreeRootId),
    setup: writeSetup(row.setup, state, scopeOnUpdate(row.setup, state.filter, now)),
  };
}
