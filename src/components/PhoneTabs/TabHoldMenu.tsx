import { useTranslation } from "react-i18next";
import styles from "./PhoneTabs.module.css";

interface Props {
  /** The tab's label, for the menu's accessible name. */
  label: string;
  pinned: boolean;
  onRename: () => void;
  onTogglePin: () => void;
  /** Absent for the only tab, which cannot be closed from here. */
  onCloseTab?: () => void;
}

/** What holding a tab in the phone's tab list offers, drawn in place under its row. */
export default function TabHoldMenu({ label, pinned, onRename, onTogglePin, onCloseTab }: Props) {
  const { t } = useTranslation(["touch", "common"]);
  return (
    <li className={styles.holdMenu}>
      <div role="group" aria-label={t("touch:tabsMenu", { name: label })}>
        <button type="button" className={styles.holdItem} onClick={onRename}>{t("touch:tabsRename")}</button>
        <button type="button" className={styles.holdItem} onClick={onTogglePin}>
          {pinned ? t("touch:tabsUnpin") : t("touch:tabsPin")}
        </button>
        {onCloseTab !== undefined && (
          <button type="button" className={styles.holdItem} onClick={onCloseTab}>{t("common:closeTab")}</button>
        )}
      </div>
    </li>
  );
}
