import { habitGroupFlowId } from "@/utils/habit-collapse";

/** The ids a cut or a copy can take, and the folds of Habit history among them, which hold no node
 * to move or copy. */
export function splitHoldable(ids: readonly string[]): { holdable: string[]; folded: string[] } {
  return {
    holdable: ids.filter((id) => habitGroupFlowId(id) === undefined),
    folded: ids.filter((id) => habitGroupFlowId(id) !== undefined),
  };
}
