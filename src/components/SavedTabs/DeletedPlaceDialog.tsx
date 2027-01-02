import { useTranslation } from "react-i18next";
import WarningConfirmModal from "@/components/WarningConfirmModal/WarningConfirmModal";
import { useSavedTabActions } from "@/hooks/use-saved-tabs";
import { useSavedTabsStore } from "@/stores/use-saved-tabs-store";
import { useSavedTabsUiStore } from "@/stores/use-saved-tabs-ui-store";

/** What opening a Saved Tab whose place was deleted says, and offers. */
export default function DeletedPlaceDialog() {
  const { t } = useTranslation("savedTabs");
  const goneId = useSavedTabsUiStore((s) => s.goneId);
  const showGone = useSavedTabsUiStore((s) => s.showGone);
  const row = useSavedTabsStore((s) => s.rows?.find((candidate) => candidate.id === goneId));
  const { remove } = useSavedTabActions();
  if (row === undefined) return null;
  return (
    <WarningConfirmModal
      heading={t("deletedHeading", { name: row.name })}
      consequences={[]}
      cancelLabel={t("keepIt")}
      actions={[{
        label: t("removeFromSaved"),
        variant: "primary",
        onClick: () => { showGone(null); void remove(row.id); },
      }]}
      onCancel={() => showGone(null)}
    />
  );
}
