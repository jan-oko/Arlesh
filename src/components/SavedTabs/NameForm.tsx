import { useRef, useEffect, type FormEvent, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import styles from "./SavedTabs.module.css";

/** The core's limit on a Saved Tab's name. */
const NAME_LIMIT = 500;

interface Props {
  heading: string;
  submitLabel: string;
  /** What the field opens holding, selected. */
  initial: string;
  onSubmit: (name: string, data: FormData) => void;
  onCancel: () => void;
  /** Further choices, under the name. */
  children?: ReactNode;
}

/** A small form for a Saved Tab's name: Enter submits, Escape is the surface's to answer. */
export default function NameForm({ heading, submitLabel, initial, onSubmit, onCancel, children }: Props) {
  const { t } = useTranslation(["savedTabs", "common"]);
  const field = useRef<HTMLInputElement>(null);

  useEffect(() => {
    field.current?.focus();
    field.current?.select();
  }, []);

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const data = new FormData(event.currentTarget);
    onSubmit(String(data.get("name") ?? ""), data);
  }

  return (
    <form className={styles.form} onSubmit={submit} aria-label={heading}>
      <strong>{heading}</strong>
      <input
        ref={field}
        className={styles.field}
        type="text"
        name="name"
        dir="auto"
        maxLength={NAME_LIMIT}
        defaultValue={initial}
        aria-label={t("savedTabs:nameLabel")}
      />
      {children}
      <div className={styles.formButtons}>
        <button type="button" className={styles.plain} onClick={onCancel}>{t("common:cancel")}</button>
        <button type="submit" className={styles.primary}>{submitLabel}</button>
      </div>
    </form>
  );
}
