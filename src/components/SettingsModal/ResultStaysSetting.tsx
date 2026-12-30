import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { pushBridge } from "@/api/push";
import { clampResultSeconds, MAX_RESULT_SECONDS, MIN_RESULT_SECONDS } from "@/utils/result-stays";
import styles from "./HabitCollapseSetting.module.css";

/**
 * How long the result of a notification's button stays on screen, and its Undo with it. Held by the
 * Android side, which reads it with the app closed. The typed text is local until committed, so a
 * half-typed number is not clamped under the cursor.
 */
export default function ResultStaysSetting() {
  const { t } = useTranslation("server");
  const [seconds, setSeconds] = useState(() => pushBridge()?.resultSeconds() ?? null);
  const [draft, setDraft] = useState<string | null>(null);
  const inputId = useId();

  if (seconds === null) return null;

  function commit(text: string): void {
    setDraft(null);
    const value = Number.parseInt(text, 10);
    if (Number.isNaN(value)) return;
    const next = clampResultSeconds(value);
    pushBridge()?.setResultSeconds(next);
    setSeconds(next);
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
