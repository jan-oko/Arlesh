import type { BoardItem } from "@/api/board";
import type { MindmapLoad } from "@/api/mindmap";

/** What is painted over one node: the fields, and the revision a board must reach to hold them. */
export interface Painted {
  epoch: string;
  revision: number;
  fields: Record<string, unknown>;
}

/** The painted nodes by id. */
export type Overlay = ReadonlyMap<string, Painted>;

/** Which run of the producer a board is, and the revision it holds. */
interface HeldAt {
  epoch: string | null;
  revision: number | null;
}

function holds(at: HeldAt, epoch: string, revision: number): boolean {
  return at.epoch === epoch && at.revision !== null && at.revision >= revision;
}

/** `overlay` without what `item` painted: the write it was shown ahead of was refused. */
function withdraw(overlay: Overlay, item: BoardItem): Overlay {
  const next = new Map(overlay);
  for (const node of item.items) {
    const painted = next.get(node.id);
    if (painted?.epoch === item.epoch && painted.revision === item.revision) next.delete(node.id);
  }
  return next.size === overlay.size ? overlay : next;
}

/**
 * `overlay` with `item` over it, newer fields winning; unchanged when the board already holds it.
 * A withdrawn item takes its paint off instead.
 */
export function withItem(overlay: Overlay, item: BoardItem, at: HeldAt): Overlay {
  if (item.withdrawn === true) return withdraw(overlay, item);
  if (holds(at, item.epoch, item.revision)) return overlay;
  const next = new Map(overlay);
  for (const node of item.items) {
    next.set(node.id, {
      epoch: item.epoch,
      revision: item.revision,
      fields: { ...overlay.get(node.id)?.fields, ...node.fields },
    });
  }
  return next;
}

/** What of `overlay` a board at `at` does not yet hold. Another run of the producer holds it all. */
export function uncovered(overlay: Overlay, at: HeldAt): Overlay {
  const kept = [...overlay].filter(([, painted]) =>
    painted.epoch === at.epoch && !holds(at, painted.epoch, painted.revision));
  return kept.length === overlay.size ? overlay : new Map(kept);
}

function paintList<T extends { id: string }>(nodes: T[], overlay: Overlay): T[] {
  if (!nodes.some((node) => overlay.has(node.id))) return nodes;
  return nodes.map((node) => {
    const painted = overlay.get(node.id);
    return painted === undefined ? node : { ...node, ...painted.fields };
  });
}

/** `load` as a window shows it: the painted fields over its nodes. `load` itself is not changed. */
export function paintLoad(load: MindmapLoad, overlay: Overlay): MindmapLoad {
  if (overlay.size === 0) return load;
  return {
    ...load,
    domains: paintList(load.domains, overlay),
    goals: paintList(load.goals, overlay),
    tasks: paintList(load.tasks, overlay),
    commitments: paintList(load.commitments, overlay),
    expectations: paintList(load.expectations, overlay),
    infos: paintList(load.infos, overlay),
    flows: paintList(load.flows, overlay),
    flow_goals: paintList(load.flow_goals, overlay),
    flow_tasks: paintList(load.flow_tasks, overlay),
    flow_commitments: paintList(load.flow_commitments, overlay),
    flow_expectations: paintList(load.flow_expectations, overlay),
  };
}
