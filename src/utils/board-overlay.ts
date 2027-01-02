import { ABOUT_COLLECTIONS, NODE_COLLECTIONS, type AddedRows, type BoardItem } from "@/api/board";
import type { MindmapLoad } from "@/api/mindmap";

/** What is painted over one node: the fields, and the revision a board must reach to hold them. */
export interface Painted {
  epoch: string;
  revision: number;
  fields: Record<string, unknown>;
}

/** Whole new rows one write was shown to make, and the revision a board must reach to hold them. */
export interface Addition {
  epoch: string;
  revision: number;
  rows: AddedRows;
}

/** What a window shows over its board: painted fields by node id, and rows it does not hold yet. */
export interface Overlay {
  painted: ReadonlyMap<string, Painted>;
  added: readonly Addition[];
}

/** Nothing over the board. */
export const NO_OVERLAY: Overlay = { painted: new Map(), added: [] };

/** Whether there is nothing to show over the board. */
export function isBare(overlay: Overlay): boolean {
  return overlay.painted.size === 0 && overlay.added.length === 0;
}

/** Which run of the producer a board is, and the revision it holds. */
interface HeldAt {
  epoch: string | null;
  revision: number | null;
}

function holds(at: HeldAt, epoch: string, revision: number): boolean {
  return at.epoch === epoch && at.revision !== null && at.revision >= revision;
}

/** `overlay` without what `item` showed: the write it was shown ahead of was refused. */
function withdraw(overlay: Overlay, item: BoardItem): Overlay {
  const ofItem = (shown: { epoch: string; revision: number }) =>
    shown.epoch === item.epoch && shown.revision === item.revision;
  const painted = new Map(overlay.painted);
  for (const node of item.items) {
    const held = painted.get(node.id);
    if (held !== undefined && ofItem(held)) painted.delete(node.id);
  }
  const added = overlay.added.filter((addition) => item.added === undefined || !ofItem(addition));
  if (painted.size === overlay.painted.size && added.length === overlay.added.length) return overlay;
  return { painted, added };
}

/**
 * `overlay` with `item` over it, newer fields winning; unchanged when the board already holds it.
 * A withdrawn item takes what it showed off instead.
 */
export function withItem(overlay: Overlay, item: BoardItem, at: HeldAt): Overlay {
  if (item.withdrawn === true) return withdraw(overlay, item);
  if (holds(at, item.epoch, item.revision)) return overlay;
  const { epoch, revision } = item;
  const painted = new Map(overlay.painted);
  for (const node of item.items) {
    painted.set(node.id, { epoch, revision, fields: { ...overlay.painted.get(node.id)?.fields, ...node.fields } });
  }
  const added = item.added === undefined ? overlay.added : [...overlay.added, { epoch, revision, rows: item.added }];
  return { painted, added };
}

/** What of `overlay` a board at `at` does not yet hold. Another run of the producer holds it all. */
export function uncovered(overlay: Overlay, at: HeldAt): Overlay {
  const isAhead = (shown: { epoch: string; revision: number }) =>
    shown.epoch === at.epoch && !holds(at, shown.epoch, shown.revision);
  const painted = new Map([...overlay.painted].filter(([, held]) => isAhead(held)));
  const added = overlay.added.filter(isAhead);
  if (painted.size === overlay.painted.size && added.length === overlay.added.length) return overlay;
  return { painted, added };
}

function paintList<T extends { id: string }>(nodes: T[], painted: Overlay["painted"]): T[] {
  if (!nodes.some((node) => painted.has(node.id))) return nodes;
  return nodes.map((node) => {
    const held = painted.get(node.id);
    return held === undefined ? node : { ...node, ...held.fields };
  });
}

/** Whether `load` already holds a node `rows` would add. */
function holdsAny(load: MindmapLoad, rows: AddedRows): boolean {
  return NODE_COLLECTIONS.some((collection) => {
    const added = rows[collection];
    if (added === undefined) return false;
    const held = new Set((load[collection] ?? []).map((node) => node.id));
    return added.some((node) => held.has(node.id));
  });
}

/** `load` with the rows of `added` after its own, collection by collection. */
function withRows(load: MindmapLoad, added: AddedRows): MindmapLoad {
  if (holdsAny(load, added)) return load;
  const grown: MindmapLoad = { ...load };
  const grow = <K extends (typeof NODE_COLLECTIONS)[number] | (typeof ABOUT_COLLECTIONS)[number]>(collection: K) => {
    const rows = added[collection];
    if (rows !== undefined) Object.assign(grown, { [collection]: [...(load[collection] ?? []), ...rows] });
  };
  NODE_COLLECTIONS.forEach(grow);
  ABOUT_COLLECTIONS.forEach(grow);
  if (added.facts !== undefined) grown.facts = { ...load.facts, ...added.facts };
  return grown;
}

/** `load` as a window shows it: added rows beside its own, painted fields over its nodes. `load`
 * itself is not changed. */
export function paintLoad(load: MindmapLoad, overlay: Overlay): MindmapLoad {
  if (isBare(overlay)) return load;
  const grown = overlay.added.reduce((board, addition) => withRows(board, addition.rows), load);
  const { painted } = overlay;
  if (painted.size === 0) return grown;
  return {
    ...grown,
    domains: paintList(grown.domains, painted),
    goals: paintList(grown.goals, painted),
    tasks: paintList(grown.tasks, painted),
    commitments: paintList(grown.commitments, painted),
    expectations: paintList(grown.expectations, painted),
    infos: paintList(grown.infos, painted),
    flows: paintList(grown.flows, painted),
    flow_goals: paintList(grown.flow_goals, painted),
    flow_tasks: paintList(grown.flow_tasks, painted),
    flow_commitments: paintList(grown.flow_commitments, painted),
    flow_expectations: paintList(grown.flow_expectations, painted),
  };
}
