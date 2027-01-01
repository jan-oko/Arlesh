import { habitGroupFlowId } from "@/utils/habit-collapse";

/** The ids a cut can take, and the folds of Habit history among them, which hold no node to move. */
export function splitCuttable(ids: readonly string[]): { cuttable: string[]; folded: string[] } {
  return {
    cuttable: ids.filter((id) => habitGroupFlowId(id) === undefined),
    folded: ids.filter((id) => habitGroupFlowId(id) !== undefined),
  };
}
