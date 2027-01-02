import { useTranslation } from "react-i18next";
import ActionIcon from "@/components/ActionIcon/ActionIcon";
import { useSavedTabStatus } from "@/hooks/use-saved-tab-status";
import { useTabsStore } from "@/stores/use-tabs-store";
import { useSavedTabsUiStore } from "@/stores/use-saved-tabs-ui-store";
import { savedTabsAnchor } from "@/utils/saved-tabs-anchor";
import styles from "./SavedTabs.module.css";

/** The bookmark beside the strip's **+**: filled while the open tab is linked. */
export default function SavedTabsButton() {
  const { t } = useTranslation("savedTabs");
  const active = useTabsStore((s) => s.tabs.find((tab) => tab.id === s.activeTabId));
  const { content } = useSavedTabStatus(active);
  const open = useSavedTabsUiStore((s) => s.surface?.kind === "menu");
  const show = useSavedTabsUiStore((s) => s.show);
  const close = useSavedTabsUiStore((s) => s.close);

  return (
    <button
      type="button"
      className={`${styles.button}${content === null ? "" : ` ${styles.buttonLinked}`}`}
      aria-label={t("title")}
      aria-haspopup="dialog"
      aria-expanded={open}
      title={t("title")}
      data-saved-tabs-button=""
      onClick={() => (open ? close() : show({ kind: "menu", at: savedTabsAnchor() }))}
    >
      <ActionIcon name="bookmark" size={15} />
    </button>
  );
}
