import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import type { ScopeKey } from "@/api/scopes";
import { useScopeLabels } from "@/hooks/use-scope-labels";
import { formatScopeAnchor } from "@/utils/scope-format";

/** Names a scope from its key alone, so nothing is read back to show it. */
export function useScopeKeyLabel(): (key: ScopeKey) => string {
  const { t } = useTranslation("scopes");
  const labels = useScopeLabels();
  return useCallback(
    (key: ScopeKey) => {
      switch (key.kind) {
        case "exact": return `${key.start} – ${key.end}`;
        case "part_of_day": return `${formatScopeAnchor("day", key.date, labels)} ${t(`part.${key.part}`)}`;
        default: return formatScopeAnchor(key.kind, key.date, labels);
      }
    },
    [labels, t],
  );
}
