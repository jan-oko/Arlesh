import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { clampSnoozeMinutes, MAX_SNOOZE_MINUTES, MIN_SNOOZE_MINUTES } from "@/utils/snooze-minutes";
import styles from "./HabitCollapseSetting.module.css";

interface SnoozeSettingProps {
  /** What the number is of, where it is not the phone's. */
  label?: string;
  /** What the device holds; `null` where notifications have no snooze. */
  minutes: number | null;
  onChange: (minutes: number) => void;
}

/**
 * The device's snooze time, of a swiped "In progress" notification and of **Ask later**. The typed
 * text is local until committed, so a half-typed number is not clamped under the cursor.
 */
export default function SnoozeSetting({ label, minutes, onChange }: SnoozeSettingProps) {
  const { t } = useTranslation("server");
  const [draft, setDraft] = useState<string | null>(null);
  const inputId = useId();

  if (minutes === null) return null;

  function commit(text: string): void {
    setDraft(null);
    const value = Number.parseInt(text, 10);
    if (!Number.isNaN(value)) onChange(clampSnoozeMinutes(value));
  }

  return (
    <div className={styles.row}>
      <label htmlFor={inputId}>{label ?? t("notifications.snooze")}</label>
      <span className={styles.field}>
        <input
          id={inputId}
          className={styles.input}
          type="number"
          inputMode="numeric"
          min={MIN_SNOOZE_MINUTES}
          max={MAX_SNOOZE_MINUTES}
          value={draft ?? String(minutes)}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={(e) => commit(e.target.value)}
          onKeyDown={(e) => { if (e.key === "Enter") commit(e.currentTarget.value); }}
        />
        <span className={styles.unit}>{t("notifications.snoozeUnit")}</span>
      </span>
    </div>
  );
}
