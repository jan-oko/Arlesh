// Where a tab may stand in a strip that holds pinned tabs (ADR 0023, decision 9): the pinned ones
// come first, and nothing moves across the boundary between them and the others.

/** What the rules read of a tab. */
export interface Pinnable {
  id: string;
  pinned: boolean;
}

/** The strip with its pinned tabs first, each group keeping its order. */
export function pinnedFirst<T extends Pinnable>(tabs: readonly T[]): T[] {
  return [...tabs.filter((tab) => tab.pinned), ...tabs.filter((tab) => !tab.pinned)];
}

/**
 * Where an arriving tab goes: a pinned one last of the pinned group, any other after the open tab
 * but never inside that group.
 */
export function insertionIndex(tabs: readonly Pinnable[], activeId: string, pinned: boolean): number {
  const pinnedCount = tabs.filter((tab) => tab.pinned).length;
  if (pinned) return pinnedCount;
  return Math.max(tabs.findIndex((tab) => tab.id === activeId) + 1, pinnedCount);
}

/** The first and last places of the group the tab at `index` stands in. */
export function groupOf(tabs: readonly Pinnable[], index: number): { first: number; last: number } {
  const pinnedCount = tabs.filter((tab) => tab.pinned).length;
  return index < pinnedCount ? { first: 0, last: pinnedCount - 1 } : { first: pinnedCount, last: tabs.length - 1 };
}

/** Whether the tab at `from` may be dragged to `to`: a place in its own group, other than its own. */
export function canMove(tabs: readonly Pinnable[], from: number, to: number): boolean {
  const moved = tabs[from];
  const target = tabs[to];
  if (moved === undefined || target === undefined || from === to) return false;
  return moved.pinned === target.pinned;
}
