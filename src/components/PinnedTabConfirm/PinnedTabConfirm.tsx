import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import WarningConfirmModal from "@/components/WarningConfirmModal/WarningConfirmModal";
import { WARNING_VARIANT } from "@/components/WarningConfirmModal/warning-confirm";
import { useTouchLayout } from "@/hooks/use-media-query";
import { useTabCommands } from "@/hooks/use-tab-commands";
import { usePinCloseStore } from "@/stores/use-pin-close-store";
import { useTabsStore } from "@/stores/use-tabs-store";
import { tabLabel } from "@/utils/tab-label";

/** "Close the pinned tab?": asked however a pinned tab is closed. */
export default function PinnedTabConfirm() {
  const { t } = useTranslation("common");
  const tabId = usePinCloseStore((s) => s.tabId);
  const dismiss = usePinCloseStore((s) => s.dismiss);
  const tab = useTabsStore((s) => s.tabs.find((candidate) => candidate.id === tabId));
  const { confirmClose } = useTabCommands();
  // The whole tree is named as the title names it on a phone, and as the strip does elsewhere.
  const wholeTree = useTouchLayout() ? t("appName") : t("tabWholeTree");

  // A tab that left while the question was up (moved to another window) takes the question along.
  useEffect(() => {
    if (tabId !== null && tab === undefined) dismiss();
  }, [tabId, tab, dismiss]);

  if (tab === undefined) return null;
  return (
    <WarningConfirmModal
      heading={t("pinnedCloseHeading", { name: tabLabel(tab, wholeTree) })}
      consequences={[]}
      actions={[{ label: t("pinnedCloseConfirm"), variant: WARNING_VARIANT.DANGER, onClick: () => confirmClose(tab.id) }]}
      onCancel={dismiss}
    />
  );
}
