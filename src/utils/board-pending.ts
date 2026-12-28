import type { PendingNodes } from "@/api/board";

/** Which run of the producer a board is, and the revision it holds. */
interface HeldAt {
  epoch: string | null;
  revision: number | null;
}

/** Whether `next` is a newer telling than `held`: another run of the producer, or a later one of it. */
export function isNewer(held: PendingNodes | null, next: PendingNodes): boolean {
  return held === null || held.epoch !== next.epoch || next.version > held.version;
}

/**
 * The nodes of `told` a window holding the board `at` marks: those still queued, and those whose
 * outcome it does not hold yet. A telling of another run of the producer says nothing about this
 * board, so it marks nothing.
 */
export function unfinishedNodes(told: PendingNodes | null, at: HeldAt | null): ReadonlySet<string> {
  if (told === null || at === null || told.epoch !== at.epoch) return new Set();
  const revision = at.revision ?? 0;
  return new Set(
    told.nodes.filter((node) => node.until === undefined || revision < node.until).map((node) => node.id),
  );
}
