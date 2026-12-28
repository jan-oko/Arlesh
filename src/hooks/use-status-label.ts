import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import type { MindmapNode } from "@/utils/tree-layout";
import { GOAL_STATUS, PROJECT_STATUS, taskStatusOf } from "@/utils/status-mapping";
import { EXPECTATION_STATUS } from "@/api/expectation-status";

/**
 * A node's status in words — a Commitment's verdict and a wait's state included. Spelled out per
 * kind and per value rather than assembled into a key, because the i18n keys are typed: a
 * vocabulary that grows a status is then a compile error here instead of a raw database word.
 */
export function useStatusLabel(): (node: MindmapNode) => string {
  const { t } = useTranslation(["status", "expectation"]);
  return useCallback(
    (node: MindmapNode): string => {
      const status = node.status ?? "";
      if (node.kind === "task") {
        const task = taskStatusOf(node);
        return task.kind === "agentic" ? t(`status:agentic.${task.status}`) : t(`status:task.${task.status}`);
      }
      if (node.kind === "goal") {
        if (status === GOAL_STATUS.ACTIVE) return t("status:goal.active");
        if (status === GOAL_STATUS.ACHIEVED) return t("status:goal.achieved");
        if (status === GOAL_STATUS.FROZEN) return t("status:goal.frozen");
        if (status === GOAL_STATUS.ARCHIVED) return t("status:goal.archived");
        return status;
      }
      if (node.kind === "project") {
        if (status === PROJECT_STATUS.ACTIVE) return t("status:project.active");
        if (status === PROJECT_STATUS.ACHIEVED) return t("status:project.achieved");
        if (status === PROJECT_STATUS.FROZEN) return t("status:project.frozen");
        if (status === PROJECT_STATUS.ARCHIVED) return t("status:project.archived");
        return status;
      }
      if (node.kind === "commitment") return t(`status:commitment.${node.verdict ?? "unresolved"}`);
      if (node.kind === "expectation") {
        return status === EXPECTATION_STATUS.RELEASED
          ? t("expectation:status.released")
          : t("expectation:status.pending");
      }
      return status;
    },
    [t],
  );
}
