import { useTranslation } from "react-i18next";
import { useFilterStore } from "@/stores/use-filter-store";
import { useDisplayStore } from "@/stores/use-display-store";

/**
 * The hover text of the Plan preset's scope: how it narrows the board, with a line above saying so
 * when it follows the current day, week, month or season.
 */
export function usePlanScopeHint(): string {
  const { t } = useTranslation(["filter"]);
  const follows = useFilterStore((s) => s.filter.planScopeFollows);
  const overlapping = useDisplayStore((s) => s.planScopeOverlapping);
  const narrows = overlapping ? t("filter:planScopeHintOverlapping") : t("filter:planScopeHint");
  return follows === undefined ? narrows : `${t(`filter:planScopeFollows.${follows}`)}\n${narrows}`;
}
