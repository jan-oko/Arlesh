import { useMemo } from "react";
import type { MindmapLoad } from "@/api/mindmap";
import { buildTree } from "@/components/MindmapView/use-mindmap-data";
import { useSavedTabsStore } from "@/stores/use-saved-tabs-store";
import { flattenNodesById } from "@/utils/mindmap-tree";
import { nodeKeyOf, isGone, type SavedPlace } from "@/utils/saved-tab-setup";
import { habitGroupFlowId } from "@/utils/habit-collapse";

const titlesByLoad = new WeakMap<MindmapLoad, ReadonlyMap<string, string>>();

/** Every node on the whole board, by its key, with its title. Built once per publication. */
function nodeTitles(load: MindmapLoad): ReadonlyMap<string, string> {
  const cached = titlesByLoad.get(load);
  if (cached !== undefined) return cached;
  const tree = buildTree(
    load.domains, load.goals, load.tasks, load.infos, load.commitments, load.flows, load.flow_goals,
    load.flow_tasks, load.flow_cycles, load.flow_dependencies, load.block_reasons, load.task_dependencies,
    load.flow_instance_nodes, load.expectations, undefined, undefined, undefined, undefined, undefined,
    load.short_ids ?? {}, new Map(), load.facts ?? {}, load.flow_commitments ?? [], load.flow_expectations ?? [],
  );
  const titles = new Map([...flattenNodesById(tree)].map(([id, node]) => [id, node.title]));
  titlesByLoad.set(load, titles);
  return titles;
}

export interface SavedTabPlaces {
  /** Whether the place was deleted. Nothing is, before the first board. */
  isGone: (place: SavedPlace | null) => boolean;
  /** The place's title, or `undefined` for the whole board, a deleted place and before the first board. */
  titleOf: (place: SavedPlace | null) => string | undefined;
}

/** What the board says about the places saved tabs are rooted at, as of the board last heard. */
export function savedTabPlaces(load: MindmapLoad | null): SavedTabPlaces {
  return {
    isGone: (place) => load !== null && place !== null && isGone(place, new Set(nodeTitles(load).keys())),
    titleOf: (place) => {
      const key = nodeKeyOf(place);
      if (load === null || key === null) return undefined;
      // A folded run of Habit history is not a node: it is named for its Habit.
      const habit = habitGroupFlowId(key);
      return nodeTitles(load).get(habit === undefined ? key : `flow-${habit}`);
    },
  };
}

export function useSavedTabPlaces(): SavedTabPlaces {
  const load = useSavedTabsStore((s) => s.load);
  return useMemo(() => savedTabPlaces(load), [load]);
}
