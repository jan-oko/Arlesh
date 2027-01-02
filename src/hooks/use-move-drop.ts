import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import { isDerivedId } from "@/api/node-id";
import { withGesture } from "@/api/gesture";
import { getErrorMessage } from "@/api/errors";
import { runGesture } from "@/api/multi-node-gestures";
import type { GestureStep } from "@/api/multi-node-gestures";
import { reparentScopeConflicts } from "@/api/tasks";
import type { ViolatingDescendant } from "@/api/tasks";
import { findNode } from "@/utils/mindmap-tree";
import { rowIdOfNodeId } from "@/utils/node-identity";
import type { MindmapNode } from "@/utils/tree-layout";
import type { DragDrop } from "@/components/MindmapView/use-drag";
import { useRefusalSentences } from "@/hooks/use-refusal-sentences";

const LOG_PREFIX = "[arlesh]";

interface Options {
  tree: MindmapNode;
  confirmScopeClamp: (conflicts: ViolatingDescendant[]) => Promise<boolean>;
  settle: () => Promise<void>;
  showToast: (toast: { nodeId: string; message: string }) => void;
}

/** The writes that bring the Time Scopes a move would orphan inside their new parent's. */
interface Clamps {
  conflicts: ViolatingDescendant[];
  steps: GestureStep[];
}

async function clampsFor(tree: MindmapNode, ids: readonly string[], parent: MindmapNode): Promise<Clamps> {
  const clamps: Clamps = { conflicts: [], steps: [] };
  const parentDbId = rowIdOfNodeId(tree, parent.id);
  // A Habit occurrence has no stored Time Scope to clamp against: a row moved onto one takes its
  // iteration's window there.
  if (isDerivedId(parentDbId)) return clamps;
  for (const id of ids) {
    const kind = findNode(tree, id)?.kind;
    if (kind !== "task" && kind !== "goal") continue;
    const nodeDbId = rowIdOfNodeId(tree, id);
    if (isDerivedId(nodeDbId)) continue;
    const { ancestor_time_scope, conflicts } = await reparentScopeConflicts(kind, nodeDbId, parent.kind, parentDbId);
    if (ancestor_time_scope === null) continue;
    for (const conflict of conflicts) {
      clamps.conflicts.push(conflict);
      clamps.steps.push({
        op: conflict.node_type === "goal" ? "update_goal" : "update_task",
        id: conflict.node_id,
        request: { time_scope: ancestor_time_scope },
      });
    }
  }
  return clamps;
}

function moveSteps(tree: MindmapNode, drop: DragDrop, parent: MindmapNode): GestureStep[] {
  return drop.ids.flatMap((id, index) => {
    const node = findNode(tree, id);
    if (node === undefined) return [];
    return [{
      op: "move", kind: node.kind, id: rowIdOfNodeId(tree, id), parent_kind: parent.kind,
      parent: rowIdOfNodeId(tree, parent.id), position: drop.position + index,
    }];
  });
}

/**
 * Moves what a drag dropped. A move that would orphan scoped items prompts once, for all of them,
 * to clamp them first, and cancelling that moves nothing. The clamps only exist because of the
 * moves, so all of them are one gesture: one request, and one Ctrl+Z. Resolves whether it moved.
 */
export function useMoveDrop({ tree, confirmScopeClamp, settle, showToast }: Options): (drop: DragDrop) => Promise<boolean> {
  const { t } = useTranslation(["warnings", "undo"]);
  const sayRefusals = useRefusalSentences();

  return useCallback(
    async (drop: DragDrop) => {
      const parent = findNode(tree, drop.targetId);
      if (parent === undefined) return false;
      const skipped = sayRefusals(drop.refusals, parent, "move");
      try {
        const clamps = await clampsFor(tree, drop.ids, parent);
        if (clamps.conflicts.length > 0 && !(await confirmScopeClamp(clamps.conflicts))) return false;
        const steps = [...clamps.steps, ...moveSteps(tree, drop, parent)];
        await withGesture(t("undo:gestures.move", { count: drop.ids.length }), () => runGesture("move-node", steps));
        await settle();
        if (skipped !== "") showToast({ nodeId: parent.id, message: skipped });
        return true;
      } catch (err) {
        console.error(`${LOG_PREFIX} move failed:`, err);
        const failure = t("warnings:moveFailed", { message: getErrorMessage(err) });
        showToast({ nodeId: parent.id, message: skipped === "" ? failure : `${skipped} ${failure}` });
        return false;
      }
    },
    [tree, confirmScopeClamp, settle, showToast, sayRefusals, t],
  );
}
