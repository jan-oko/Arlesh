import { create } from "zustand";
import type { MindmapLoad } from "@/api/mindmap";
import type { SavedTab } from "@/api/saved-tabs";

/** What a write does to the list. */
export type SavedWriteKind = "create" | "update" | "delete" | "move";

/** What the server answered a write with: the row as it now is, or that it is gone. */
export type SavedAnswer = { row: SavedTab } | { deleted: true } | { moved: true };

/** One write of this window's that the board does not hold yet. */
export interface SavedWrite {
  key: number;
  kind: SavedWriteKind;
  id: string;
  /** What the notice calls it. */
  name: string;
  /** `null` while the server has not answered: nothing of the write is drawn until it has. */
  answer: SavedAnswer | null;
}

interface SavedTabsStore {
  /**
   * The list as this window draws it, in the user's order: the board's rows, with what the server
   * has already answered this window laid over them. `null` before the first board, which is not
   * the same as an empty list: nothing is then greyed and no link judged.
   */
  rows: readonly SavedTab[] | null;
  /** The latest board heard, which a Saved Tab's place is judged against. */
  load: MindmapLoad | null;
  writes: readonly SavedWrite[];
  /** Takes in a publication of the board. The list stays as last heard while no view holds one. */
  receive: (load: MindmapLoad) => void;
  begin: (kind: SavedWriteKind, id: string, name: string) => number;
  answer: (key: number, answer: SavedAnswer) => void;
  /** Forgets a write: the board holds it, or it was refused. */
  finish: (key: number) => void;
}

function inOrder(a: SavedTab, b: SavedTab): number {
  return a.position - b.position || a.id.localeCompare(b.id);
}

function applied(rows: readonly SavedTab[], { id, answer }: SavedWrite): readonly SavedTab[] {
  if (answer === null || "moved" in answer) return rows;
  const others = rows.filter((row) => row.id !== id);
  return "deleted" in answer ? others : [...others, answer.row];
}

function shown(load: MindmapLoad | null, writes: readonly SavedWrite[]): readonly SavedTab[] | null {
  if (load === null) return null;
  return [...writes.reduce(applied, load.saved_tabs ?? [])].sort(inOrder);
}

/** The same list, by reference where nothing in it changed, so that nobody is woken for nothing. */
function held(previous: readonly SavedTab[] | null, next: readonly SavedTab[] | null): readonly SavedTab[] | null {
  if (previous === null || next === null || previous.length !== next.length) return next;
  const same = next.every((row, index) => {
    const other = previous[index];
    return other !== undefined && other.id === row.id && other.name === row.name && other.setup === row.setup
      && other.position === row.position && other.place?.kind === row.place?.kind && other.place?.id === row.place?.id;
  });
  return same ? previous : next;
}

let lastKey = 0;

/** This window's one copy of the saved tabs (ADR 0023), which every surface draws. */
export const useSavedTabsStore = create<SavedTabsStore>()((set) => {
  function change(next: (state: SavedTabsStore) => Partial<Pick<SavedTabsStore, "load" | "writes">>): void {
    set((state) => {
      const { load = state.load, writes = state.writes } = next(state);
      return { load, writes, rows: held(state.rows, shown(load, writes)) };
    });
  }

  return {
    rows: null,
    load: null,
    writes: [],
    receive: (load) => change(() => ({ load })),
    begin: (kind, id, name) => {
      lastKey += 1;
      const key = lastKey;
      change((state) => ({ writes: [...state.writes, { key, kind, id, name, answer: null }] }));
      return key;
    },
    answer: (key, answer) =>
      change((state) => ({ writes: state.writes.map((write) => (write.key === key ? { ...write, answer } : write)) })),
    finish: (key) => change((state) => ({ writes: state.writes.filter((write) => write.key !== key) })),
  };
});

/** Whether a write of this Saved Tab is still waiting for the server. */
export function isWaiting(writes: readonly SavedWrite[], id: string): boolean {
  return writes.some((write) => write.id === id && write.answer === null);
}
