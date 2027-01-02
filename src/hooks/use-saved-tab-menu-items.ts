import { useTranslation } from "react-i18next";
import type { TabMenuItem } from "@/components/TabContextMenu/TabContextMenu";
import { useSavedTabStatus } from "@/hooks/use-saved-tab-status";
import { useSavedTabActions } from "@/hooks/use-saved-tabs";
import { useSavedTabsUiStore, type SurfaceAnchor } from "@/stores/use-saved-tabs-ui-store";
import type { Tab } from "@/stores/use-tabs-store";

/** The saving entries of a tab's menu, with its save field opened at `at`. */
export function useSavedTabMenuItems(tab: Tab | undefined, at: SurfaceAnchor | null): TabMenuItem[] {
  const { t } = useTranslation("savedTabs");
  const { content, changed, canUpdate } = useSavedTabStatus(tab);
  const { update, back } = useSavedTabActions();
  const show = useSavedTabsUiStore((s) => s.show);
  if (tab === undefined) return [];
  const openForm = () => show({ kind: "save", tabId: tab.id, at, fromMenu: false });
  if (content === null) return [{ label: t("saveTab"), run: openForm }];
  return [
    { label: t("update"), run: () => void update(tab.id), disabled: !canUpdate },
    ...(changed ? [{ label: t("back"), run: () => back(tab.id) }] : []),
    { label: t("saveAsNew"), run: openForm },
  ];
}
