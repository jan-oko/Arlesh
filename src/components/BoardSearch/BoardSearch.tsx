import { useState } from "react";
import { useMindmapStore } from "@/stores/use-mindmap-store";
import type { MindmapNode } from "@/utils/tree-layout";
import SearchSession from "./SearchSession";

interface Props {
  tree: MindmapNode;
  allTasksAndGoals: MindmapNode[];
  settle: () => Promise<void>;
  /** `Enter` on a result. What entering means is the view's to say. */
  onSelect: (nodeId: string) => void;
}

/**
 * The `Ctrl+O` node search every view offers, and everything its keys open.
 *
 * Nothing is mounted until the search is first opened; from then on it stays, since an editor, a
 * toast or a question it raised outlives the search itself.
 */
export default function BoardSearch(props: Props) {
  const searchOpen = useMindmapStore((s) => s.searchOpen);
  const [used, setUsed] = useState(false);
  if (searchOpen && !used) setUsed(true);
  return used || searchOpen ? <SearchSession {...props} /> : null;
}
