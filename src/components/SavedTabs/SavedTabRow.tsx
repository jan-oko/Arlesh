import { useTranslation } from "react-i18next";
import type { SavedTab } from "@/api/saved-tabs";
import type { SavedTabLine } from "@/hooks/use-saved-tab-lines";
import styles from "./SavedTabs.module.css";

const MORE_ICON = "⋯";

interface Props {
  row: SavedTab;
  line: SavedTabLine;
  /** The id of the row's main button, which the search field names as its highlight. */
  optionId: string;
  /** Where the keyboard's highlight is; the mouse has its own, fainter, look. */
  highlighted: boolean;
  /** A write of this row is waiting for the server. */
  waiting: boolean;
  /** Whether its own actions are shown. */
  expanded: boolean;
  onOpen: () => void;
  onToggleMore: () => void;
  onOpenInNew: () => void;
  onRename: () => void;
  onRemove: () => void;
}

/** One Saved Tab in the list: its name, what it opens on, and a **⋯** for the rest. */
export default function SavedTabRow({
  row, line, optionId, highlighted, waiting, expanded, onOpen, onToggleMore, onOpenInNew, onRename, onRemove,
}: Props) {
  const { t } = useTranslation("savedTabs");

  return (
    <li className={styles.item}>
      <div className={`${styles.row}${highlighted ? ` ${styles.highlighted}` : ""}`}>
        <button
          type="button"
          id={optionId}
          className={`${styles.open}${line.gone ? ` ${styles.gone}` : ""}`}
          aria-current={highlighted ? "true" : undefined}
          onClick={onOpen}
        >
          <span className={styles.name} dir="auto">{row.name}</span>
          <span className={styles.line} dir="auto">{waiting ? t("savingRow") : line.text}</span>
        </button>
        <button
          type="button"
          className={styles.more}
          aria-expanded={expanded}
          aria-label={t("more", { name: row.name })}
          onClick={onToggleMore}
        >
          <span aria-hidden="true">{MORE_ICON}</span>
        </button>
      </div>
      {expanded && (
        <div className={styles.rowActions}>
          <button type="button" className={styles.plain} onClick={onOpenInNew}>{t("openInNew")}</button>
          <button type="button" className={styles.plain} disabled={waiting} onClick={onRename}>{t("rename")}</button>
          <button type="button" className={styles.plain} disabled={waiting} onClick={onRemove}>{t("remove")}</button>
        </div>
      )}
    </li>
  );
}
