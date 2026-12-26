import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import { useStatusCycle } from "@/hooks/use-status-cycle";
import { useCommitmentVerdict } from "@/hooks/use-commitment-verdict";
import { useMindmapStore } from "@/stores/use-mindmap-store";
import { findNode } from "@/utils/mindmap-tree";
import { isNodeBlocked } from "@/utils/tree-layout";
import type { MindmapNode } from "@/utils/tree-layout";

/**
 * What `Enter` does to a node selected in the views, for a node named by the `Ctrl+O` search or its
 * card: a Task steps its status, a Goal toggles achieved, a Commitment cycles its verdict, a wait is
 * released or the release taken back — through the same writers, so one `Ctrl+Z` takes it back.
 *
 * What the views refuse is refused here out loud, and a kind `Enter` does nothing to says so.
 */
export function useResultCycle(tree: MindmapNode) {
  const { t } = useTranslation(["warnings", "stepsView", "nodeKinds"]);
  const showToast = useMindmapStore((s) => s.showToast);
  const find = useCallback((id: string) => findNode(tree, id), [tree]);
  const { cycleStatus, toggleStarted, occurrencePrompt, confirmOccurrence, cancelOccurrence } = useStatusCycle({ findNode: find, showToast });
  const { cycleVerdict } = useCommitmentVerdict({ findNode: find, showToast });

  /** Says why a blocked node's step is refused. `false` when it is not blocked. */
  const refuseBlocked = useCallback(
    (node: MindmapNode): boolean => {
      if (!isNodeBlocked(node)) return false;
      const reasons = [...(node.blockReasons ?? []), ...(node.virtualBlockers ?? [])].join("; ");
      showToast({ nodeId: node.id, message: t("stepsView:refusedBlocked", { title: node.title, reasons }) });
      return true;
    },
    [showToast, t],
  );

  /** `Alt+Enter`, as in the views: Started, or a hand back to the agent. Only a Task takes it. */
  const start = useCallback(
    (nodeId: string) => {
      const node = find(nodeId);
      if (node === undefined || node.kind !== "task" || refuseBlocked(node)) return;
      toggleStarted(nodeId);
    },
    [find, refuseBlocked, toggleStarted],
  );

  /** `false` when nothing was asked for. A writer may still refuse what was, and then says why. */
  const cycle = useCallback(
    (nodeId: string): boolean => {
      const node = find(nodeId);
      if (node === undefined) return false;
      const title = node.title;
      switch (node.kind) {
        case "commitment":
          cycleVerdict(nodeId);
          return true;
        case "task":
        case "goal":
          if (refuseBlocked(node)) return false;
          cycleStatus(nodeId);
          return true;
        case "expectation":
          cycleStatus(nodeId);
          return true;
        case "flow_goal":
        case "flow_task":
        case "flow_commitment":
        case "flow_expectation":
          showToast({ nodeId, message: t("warnings:searchNothingToCycleTemplate", { title }) });
          return false;
        default:
          showToast({ nodeId, message: t("warnings:searchNothingToCycle", { title, kind: t(`nodeKinds:${node.kind}`) }) });
          return false;
      }
    },
    [find, cycleStatus, cycleVerdict, refuseBlocked, showToast, t],
  );

  return { cycle, start, occurrencePrompt, confirmOccurrence, cancelOccurrence };
}
