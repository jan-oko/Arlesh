import { useTranslation } from "react-i18next";
import { useSavedTabStatus } from "@/hooks/use-saved-tab-status";
import { useSavedTabActions } from "@/hooks/use-saved-tabs";
import type { Tab } from "@/stores/use-tabs-store";
import styles from "./SavedTabs.module.css";

interface Props {
  tab: Tab;
  /** Opens the save field for the tab. */
  onSaveAs: () => void;
  /** An action that leaves nothing for the menu to show was pressed. */
  onDone: () => void;
}

/** The menu's first lines, about the open tab. */
export default function CurrentTabActions({ tab, onSaveAs, onDone }: Props) {
  const { t } = useTranslation("savedTabs");
  const { content, changed, canUpdate } = useSavedTabStatus(tab);
  const { update, back } = useSavedTabActions();

  const heading = content === null
    ? t("thisTab")
    : t(changed ? "thisTabChanged" : "thisTabNamed", { name: content.name });

  return (
    <div className={styles.current}>
      <span className={styles.secondary} dir="auto">{heading}</span>
      <div className={styles.buttons}>
        {content === null ? (
          <button type="button" className={styles.primary} onClick={onSaveAs}>{t("saveThis")}</button>
        ) : (
          <>
            <button
              type="button"
              className={styles.plain}
              disabled={!canUpdate}
              onClick={() => { onDone(); void update(tab.id); }}
            >
              {t("updateShort")}
            </button>
            {changed && (
              <button type="button" className={styles.plain} onClick={() => { onDone(); back(tab.id); }}>
                {t("back")}
              </button>
            )}
            <button type="button" className={styles.plain} onClick={onSaveAs}>{t("saveAsNewShort")}</button>
          </>
        )}
      </div>
    </div>
  );
}
