import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { clampResultSeconds, MAX_RESULT_SECONDS, MIN_RESULT_SECONDS } from "@/utils/result-stays";
import styles from "./HabitCollapseSetting.module.css";

interface ResultStaysSettingProps {
  /** What the device holds; `null` where notifications have no buttons. */
  seconds: number | null;
  onChange: (seconds: number) => void;
}

/**
 * How long the result of a notification's button stays on screen, and its Undo with it. Held by the
 * device (the Android side on a phone, the shell on a desktop). The typed text is local until
 * committed, so a half-typed number is not clamped under the cursor.
 */
export default function ResultStaysSetting({ seconds, onChange }: ResultStaysSettingProps) {
  const { t } = useTranslation("server");
  const [draft, setDraft] = useState<string | null>(null);
  const inputId = useId();

  if (seconds === null) return null;

  function commit(text: string): void {
    setDraft(null);
    const value = Number.parseInt(text, 10);
    if (!Number.isNaN(value)) onChange(clampResultSeconds(value));
  }

  return (
    <div className={styles.row}>
      <label htmlFor={inputId}>{t("notifications.resultStays")}</label>
      <span className={styles.field}>
        <input
          id={inputId}
          className={styles.input}
          type="number"
          inputMode="numeric"
          min={MIN_RESULT_SECONDS}
          max={MAX_RESULT_SECONDS}
          value={draft ?? String(seconds)}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={(e) => commit(e.target.value)}
          onKeyDown={(e) => { if (e.key === "Enter") commit(e.currentTarget.value); }}
        />
        <span className={styles.unit}>{t("notifications.resultStaysUnit")}</span>
      </span>
    </div>
  );
}
