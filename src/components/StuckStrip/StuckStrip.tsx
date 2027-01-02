import { useTranslation } from "react-i18next";
import { useStuckList } from "@/hooks/use-stuck-list";
import { useStuckStore } from "@/stores/use-stuck-store";
import StuckLabel from "./StuckLabel";
import StuckList from "./StuckList";
import styles from "./StuckStrip.module.css";

/**
 * Says that changes are not saved because one is stuck, under the top bar in every window. It
 * cannot be dismissed: it is there for as long as it is true.
 */
export default function StuckStrip() {
  const { t } = useTranslation("stuck");
  const lines = useStuckList();
  const isListShown = useStuckStore((s) => s.isListShown);
  const toggleList = useStuckStore((s) => s.toggleList);
  const ask = useStuckStore((s) => s.ask);
  const stuck = lines.find((line) => line.isStuck);
  if (stuck === undefined) return null;
  return (
    // The strip's buttons answer their own keys: Enter here must not also act on the board.
    <div className={styles.strip} data-owns-keys="">
      <div className={styles.line}>
        <span className={styles.text} role="alert">
          <strong className={styles.count}>{t("banner", { count: lines.length })}</strong>{" "}
          {t("stuckOn")} <StuckLabel label={stuck.label} />
        </span>
        <button type="button" className={styles.button} aria-expanded={isListShown} onClick={toggleList}>
          {isListShown ? t("hide") : t("show")}
        </button>
        <button type="button" className={styles.button} onClick={() => ask("restart")}>
          {t("restart")}
        </button>
      </div>
      {isListShown && <StuckList lines={lines} />}
    </div>
  );
}
