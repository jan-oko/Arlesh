import { useTranslation } from "react-i18next";
import type { StuckLine } from "@/hooks/use-stuck-list";
import StuckLabel from "./StuckLabel";
import styles from "./StuckStrip.module.css";

interface Props {
  lines: StuckLine[];
}

/** The changes that are not saved, the oldest first. Focusable, so a long one scrolls by keyboard. */
export default function StuckList({ lines }: Props) {
  const { t } = useTranslation("stuck");
  return (
    <ol className={styles.list} aria-label={t("listLabel")} tabIndex={0}>
      {lines.map((line, index) => (
        <li key={index} className={styles.item}>
          <span className={styles.what}><StuckLabel label={line.label} /></span>
          <span className={line.isStuck ? styles.stuckState : styles.state}>{line.state}</span>
        </li>
      ))}
    </ol>
  );
}
