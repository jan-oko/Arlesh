import { useState, type KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";
import { quitLosingChanges, restartLosingChanges } from "@/api/stuck";
import StuckList from "@/components/StuckStrip/StuckList";
import { useInputCapture } from "@/hooks/use-input-capture";
import { useStuckList, type StuckLine } from "@/hooks/use-stuck-list";
import { useStuckStore, type StuckAsk } from "@/stores/use-stuck-store";
import { changeText } from "@/utils/change-names";
import styles from "./StuckDialog.module.css";

/** Keeps Tab inside the dialog. */
function keepFocus(event: KeyboardEvent<HTMLDivElement>): void {
  const stops = [...event.currentTarget.querySelectorAll<HTMLElement>("button, [tabindex]")];
  const edge = event.shiftKey ? stops[0] : stops[stops.length - 1];
  if (document.activeElement !== edge) return;
  event.preventDefault();
  (event.shiftKey ? stops[stops.length - 1] : stops[0])?.focus();
}

interface DialogProps {
  asking: StuckAsk;
  lines: StuckLine[];
  onKeepWaiting: () => void;
}

function Dialog({ asking, lines, onKeepWaiting }: DialogProps) {
  const { t } = useTranslation(["stuck", "undo"]);
  const [copied, setCopied] = useState<boolean | null>(null);
  useInputCapture();
  const isQuit = asking === "quit";
  const count = lines.length;
  const heading = isQuit ? t("stuck:quitHeading", { count }) : t("stuck:restartHeading", { count });

  const copy = () => {
    const text = lines.map((line) => changeText(t, line.label)).join("\n");
    navigator.clipboard.writeText(text).then(() => setCopied(true), () => setCopied(false));
  };
  const leave = () => {
    (isQuit ? quitLosingChanges() : restartLosingChanges()).catch((error: unknown) => {
      console.warn("[arlesh] could not leave the app:", error);
    });
  };

  return (
    <div className={styles.overlay} onClick={onKeepWaiting}>
      <div
        className={styles.dialog}
        role="alertdialog"
        aria-modal="true"
        aria-label={heading}
        data-owns-keys=""
        onClick={(event) => event.stopPropagation()}
        onKeyDown={(event) => {
          if (event.key === "Escape") onKeepWaiting();
          if (event.key === "Tab") keepFocus(event);
        }}
      >
        <h2 className={styles.heading}>{heading}</h2>
        <p className={styles.body}>{t("stuck:body", { count })}</p>
        <StuckList lines={lines} />
        <div className={styles.actions}>
          <button type="button" className={styles.button} onClick={copy}>
            {copied === null ? t("stuck:copyList") : t(copied ? "stuck:copied" : "stuck:copyFailed")}
          </button>
          <button type="button" autoFocus className={styles.button} onClick={onKeepWaiting}>
            {t("stuck:keepWaiting")}
          </button>
          <button type="button" className={styles.leave} onClick={leave}>
            {isQuit ? t("stuck:quit") : t("stuck:restart")}
          </button>
        </div>
      </div>
    </div>
  );
}

/** Asks before a restart or a quit loses the changes that are not saved. */
export default function StuckDialog() {
  const asking = useStuckStore((s) => s.asking);
  const ask = useStuckStore((s) => s.ask);
  const lines = useStuckList();
  if (asking === null || lines.length === 0) return null;
  return <Dialog asking={asking} lines={lines} onKeepWaiting={() => ask(null)} />;
}
