import { useEffect, useId, useRef } from "react";
import type { KeyboardEvent } from "react";
import { Trans, useTranslation } from "react-i18next";
import "@/styles/tokens.css";
import { useReplyWindow } from "@/hooks/use-reply-window";
import { useThemeStore } from "@/stores/use-theme-store";
import answer from "@/components/AnswerField/AnswerField.module.css";
import styles from "./ReplyWindow.module.css";

/**
 * The small window a notification's **Reply** or **Request changes** opens where the notification
 * service has no text field: the question, a field, Send and Cancel. Ctrl+Enter sends and Escape
 * cancels. It is drawn as the Task editor's answer box is.
 */
export default function ReplyWindow() {
  const { t } = useTranslation("expectation");
  const theme = useThemeStore((s) => s.theme);
  const fieldId = useId();
  const { view, text, type, send, cancel, canSend, failure, closedToSending } = useReplyWindow();

  const fieldRef = useRef<HTMLTextAreaElement>(null);
  const shown = view !== null;

  // Once, as the field appears: a kept text is carried on from its end.
  useEffect(() => {
    const field = fieldRef.current;
    if (shown && field !== null) field.setSelectionRange(field.value.length, field.value.length);
  }, [shown]);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  function handleKey(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      cancel();
    } else if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      send();
    }
  }

  return (
    <main className={styles.window} onKeyDown={handleKey}>
      <div className={`${answer.answer} ${styles.text}`}>
        {view !== null && (
          <>
            <span className={answer.label} dir="auto">{view.task}</span>
            <h1 className={`${answer.question} ${styles.heading}`}>
              {/* The wait's title keeps its own direction beside the English words. */}
              <Trans
                t={t}
                i18nKey={view.requestsChanges ? "replyWindowChangesHeading" : "replyWindowReplyHeading"}
                components={{ title: <bdi>{view.heading}</bdi> }}
              />
            </h1>
            {view.details !== "" && <span className={answer.note} dir="auto">{view.details}</span>}
          </>
        )}
      </div>
      <div className={answer.answer}>
        {view?.open === false && <p className={styles.notice} role="alert">{t("replyWindowGone")}</p>}
        {failure !== null && <p className={styles.notice} role="alert">{failure}</p>}
        {view !== null && (
          <>
            <label className={answer.label} htmlFor={fieldId}>{t(view.requestsChanges ? "reviewNoteLabel" : "agentAnswer")}</label>
            {/* The window exists to be typed in. */}
            <textarea
              autoFocus
              ref={fieldRef}
              id={fieldId}
              className={`${answer.field} ${styles.field}`}
              dir="auto"
              rows={4}
              value={text}
              readOnly={closedToSending}
              placeholder={t(view.requestsChanges ? "replyWindowChangesHint" : "replyWindowAnswerHint")}
              onChange={(event) => type(event.target.value)}
            />
          </>
        )}
        <div className={styles.buttons}>
          <button type="button" className={answer.secondary} onClick={cancel}>{t("replyWindowCancel")}</button>
          <button type="button" className={answer.send} disabled={!canSend} onClick={send}>{t("answerSend")}</button>
        </div>
      </div>
    </main>
  );
}
