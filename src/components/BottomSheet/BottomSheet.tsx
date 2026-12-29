import { useEffect, useRef, type KeyboardEvent, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import styles from "./BottomSheet.module.css";

/** The close button's glyph; its accessible name is the translated "Close". */
const CLOSE_GLYPH = "✕";

interface Props {
  title: string;
  onClose: () => void;
  /** A muted line under the title. */
  note?: string;
  /** What Escape (Android's back) does, where it must first undo something inside; else it closes. */
  onEscape?: () => void;
  children: ReactNode;
}

/**
 * A sheet that rises from the bottom of the screen over a dimmed backdrop: the phone layout's form
 * for a menu or a picker (`docs/spec/touch.md`). A tap on the backdrop, the close button or Escape
 * dismisses it.
 *
 * It does not capture the keyboard (`useInputCapture`): the command palette is one, and the
 * bindings it lists have to stay live while it is open, since running one is what it is for.
 */
export default function BottomSheet({ title, onClose, note, onEscape = onClose, children }: Props) {
  const { t } = useTranslation("touch");
  const sheetRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    // Into the sheet, so Escape reaches it — unless a field inside has already taken the focus
    // (`autoFocus`, which React applies when it mounts, before this runs): moving it out would
    // drop the field's focus and with it the phone's soft keyboard.
    const sheet = sheetRef.current;
    if (sheet !== null && !sheet.contains(document.activeElement)) sheet.focus();
  }, []);

  function handleKeyDown(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    event.stopPropagation();
    onEscape();
  }

  return (
    <div className={styles.backdrop} onClick={onClose}>
      <div
        ref={sheetRef}
        className={styles.sheet}
        role="dialog"
        aria-label={title}
        tabIndex={-1}
        onClick={(event) => event.stopPropagation()}
        onKeyDown={handleKeyDown}
      >
        <div className={styles.grab} aria-hidden="true" />
        <header className={styles.header}>
          <h2 className={styles.title}>{title}</h2>
          <button type="button" className={styles.close} aria-label={t("sheetClose")} onClick={onClose}>{CLOSE_GLYPH}</button>
        </header>
        {note !== undefined && <p className={styles.note}>{note}</p>}
        <div className={styles.body} data-sheet-body="">{children}</div>
      </div>
    </div>
  );
}
