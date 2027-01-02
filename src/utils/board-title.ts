import type { MindmapLoad } from "@/api/mindmap";

/**
 * The title of the node `id` on the board, whatever its kind: a node's `title`, or a note's `body`.
 * `null` when the board holds no such node, as for one not yet published.
 */
export function titleOnBoard(load: MindmapLoad, id: string): string | null {
  for (const rows of Object.values(load)) {
    if (!Array.isArray(rows)) continue;
    const found: unknown = rows.find((row: unknown) => (
      typeof row === "object" && row !== null && Reflect.get(row, "id") === id
    ));
    if (typeof found !== "object" || found === null) continue;
    const title: unknown = Reflect.get(found, "title") ?? Reflect.get(found, "body");
    if (typeof title === "string" && title !== "") return title;
  }
  return null;
}
