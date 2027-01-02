import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import { useSavedTabPlaces } from "@/hooks/use-saved-tab-places";
import { useScopeKeyLabel } from "@/hooks/use-scope-key-label";
import { useSavedTabsStore } from "@/stores/use-saved-tabs-store";
import type { View } from "@/stores/use-view-store";
import { readSetup, type SavedContent } from "@/utils/saved-tab-setup";
import { presetInForce } from "@/utils/view-preset";

/** The line under a Saved Tab's name, and whether its place was deleted. */
export interface SavedTabLine {
  text: string;
  gone: boolean;
}

/** Says what a Saved Tab opens on: `place · view · preset`, and its scope if it has one. */
export function useSavedTabLines(): (content: SavedContent) => SavedTabLine {
  const { t } = useTranslation(["savedTabs", "common", "listView"]);
  const places = useSavedTabPlaces();
  const scopeLabel = useScopeKeyLabel();
  const known = useSavedTabsStore((s) => s.load !== null);

  return useCallback(
    (content) => {
      if (places.isGone(content.place)) return { text: t("savedTabs:placeDeleted"), gone: true };
      const { view, filter, listFilter } = readSetup(content.setup);
      const viewLabels: Record<View, string> = {
        mindmap: t("common:viewMindmap"),
        list: t("common:viewList"),
        plan: t("common:viewPlan"),
        steps: t("common:viewSteps"),
        zen: t("common:viewZen"),
      };
      const place = content.place === null ? t("common:tabWholeTree") : known ? places.titleOf(content.place) : undefined;
      const preset = presetInForce(view.view, filter.statusMode, listFilter.preset);
      const scope = filter.planScope === null
        ? undefined
        : filter.planScope.kind === "current"
          ? t(`savedTabs:currentScope.${filter.planScope.scope}`)
          : scopeLabel(filter.planScope);
      const parts = [place, viewLabels[view.view], t(`listView:preset.${preset}`), scope];
      return { text: parts.filter((part) => part !== undefined).join(" · "), gone: false };
    },
    [t, places, scopeLabel, known],
  );
}
