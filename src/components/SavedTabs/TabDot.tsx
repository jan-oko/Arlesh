import { useTranslation } from "react-i18next";
import { useSavedTabStatus } from "@/hooks/use-saved-tab-status";
import type { Tab } from "@/stores/use-tabs-store";
import styles from "./SavedTabs.module.css";

interface Props {
  tab: Tab;
}

/** The mark on a linked tab once it differs from its Saved Tab; nothing while it matches. */
export default function TabDot({ tab }: Props) {
  const { t } = useTranslation("savedTabs");
  const { content, changed } = useSavedTabStatus(tab);
  if (content === null || !changed) return null;
  return <span className={styles.dot} role="img" aria-label={t("changed")} title={t("dotTip", { name: content.name })} />;
}
