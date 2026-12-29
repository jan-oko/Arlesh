import { useLayoutEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import ActionIcon from "@/components/ActionIcon/ActionIcon";
import styles from "./PhoneTabs.module.css";

interface Props {
  /** The name the tab has now; empty when it has none. */
  name: string;
  /** What clearing the name gives back. */
  placeholder: string;
  onCommit: (name: string) => void;
  onCancel: () => void;
}

/**
 * A tab row's rename: the field, focused and selected as it mounts, and Done. Done, the keyboard's
 * Done and losing focus save. Android's back is the sheet's to deliver (it cancels).
 */
export default function TabRenameField({ name, placeholder, onCommit, onCancel }: Props) {
  const { t } = useTranslation(["common", "touch"]);
  const ref = useRef<HTMLInputElement>(null);

  // In the commit of the lift that asked for it, not on a timer: Android raises the keyboard only
  // for a focus made inside the gesture.
  useLayoutEffect(() => {
    ref.current?.focus();
    ref.current?.select();
  }, []);

  return (
    <>
      <input
        ref={ref}
        className={styles.field}
        aria-label={t("common:tabName")}
        defaultValue={name}
        placeholder={placeholder}
        enterKeyHint="done"
        dir="auto"
        onKeyDown={(event) => {
          if (event.key === "Enter") { event.preventDefault(); onCommit(event.currentTarget.value); }
          if (event.key === "Escape") { event.stopPropagation(); onCancel(); }
        }}
        onBlur={(event) => onCommit(event.currentTarget.value)}
      />
      <button
        type="button"
        className={styles.done}
        aria-label={t("touch:tabsDone")}
        // The field keeps the focus through the press, so the button is still here for the click.
        onMouseDown={(event) => event.preventDefault()}
        onClick={() => onCommit(ref.current?.value ?? name)}
      >
        <ActionIcon name="approve" size={24} />
      </button>
    </>
  );
}
