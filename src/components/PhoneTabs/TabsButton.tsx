import { useTranslation } from "react-i18next";
import ActionIcon from "@/components/ActionIcon/ActionIcon";
import { useTabListStore } from "@/stores/use-tab-list-store";
import styles from "./PhoneTabs.module.css";

interface Props {
  /** How many tabs are open; with one, the icon stands alone. */
  count: number;
}

/** The control after the phone top bar's title: a stack of cards and the tab count, opening the list. */
export default function TabsButton({ count }: Props) {
  const { t } = useTranslation("touch");
  const open = useTabListStore((s) => s.open);
  return (
    <button
      type="button"
      className={styles.control}
      aria-haspopup="dialog"
      aria-label={count > 1 ? t("tabsCount", { count }) : t("tabsOpen")}
      onClick={open}
    >
      <ActionIcon name="tabs" size={18} />
      {count > 1 && <b className={styles.count}>{count}</b>}
    </button>
  );
}
